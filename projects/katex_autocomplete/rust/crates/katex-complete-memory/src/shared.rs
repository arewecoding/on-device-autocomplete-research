//! A memory that the engine and the host share (decision M13).

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError, RwLock, TryLockError};

use katex_complete::{CandidateProvider, CompletionContext, Proposal};

use crate::Memory;

/// A [`Memory`] behind a lock. The engine owns one clone, through its
/// provider; the host keeps another.
///
/// A write that panicked may have left the memory out of step with itself, so
/// the next [`read`](Self::read), [`write`](Self::write) or
/// [`replace`](Self::replace) empties it before it goes on.
#[derive(Clone)]
pub struct SharedMemory(Arc<Shared>);

struct Shared {
    memory: RwLock<Memory>,
    /// Writes that wait for the lock. The provider stays off the lock while
    /// there are any, as completions on several threads can otherwise keep a
    /// write waiting for a long time.
    waiting: AtomicUsize,
}

impl SharedMemory {
    /// Shares `memory`.
    #[must_use]
    pub fn new(memory: Memory) -> Self {
        Self(Arc::new(Shared {
            memory: RwLock::new(memory),
            waiting: AtomicUsize::new(0),
        }))
    }

    /// Runs `f` on the memory. It waits for a write to end. `f` must not call
    /// this memory again.
    pub fn read<R>(&self, f: impl FnOnce(&Memory) -> R) -> R {
        loop {
            if let Ok(memory) = self.0.memory.read() {
                return f(&memory);
            }
            // The guard of the failed read is gone, so this can write.
            self.write(|_| ());
        }
    }

    /// Runs `f` on the memory, alone. `f` must not call this memory again.
    pub fn write<R>(&self, f: impl FnOnce(&mut Memory) -> R) -> R {
        // A count that only steers the provider, so no ordering with the
        // memory is needed: the lock gives that.
        self.0.waiting.fetch_add(1, Ordering::Relaxed);
        let mut memory = self
            .0
            .memory
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        self.0.waiting.fetch_sub(1, Ordering::Relaxed);
        // Looked at under the lock, so that one caller clears once.
        if self.0.memory.is_poisoned() {
            memory.clear();
            self.0.memory.clear_poison();
        }
        f(&mut memory)
    }

    /// Swaps in a memory built off the lock, as after a restore or a change of
    /// vault.
    pub fn replace(&self, memory: Memory) {
        let old = self.write(|held| std::mem::replace(held, memory));
        // Freed after the lock is.
        drop(old);
    }

    /// A provider that proposes from this memory.
    #[must_use]
    pub fn provider(&self) -> MemoryProvider {
        MemoryProvider(self.clone())
    }
}

impl fmt::Debug for SharedMemory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_tuple("SharedMemory");
        match self.0.memory.try_read() {
            Ok(memory) => debug.field(&*memory),
            Err(TryLockError::WouldBlock) => debug.field(&format_args!("<locked>")),
            Err(TryLockError::Poisoned(_)) => debug.field(&format_args!("<poisoned>")),
        };
        debug.finish()
    }
}

/// The [`CandidateProvider`] of a [`SharedMemory`].
#[derive(Clone)]
pub struct MemoryProvider(SharedMemory);

impl fmt::Debug for MemoryProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MemoryProvider").field(&self.0).finish()
    }
}

impl CandidateProvider for MemoryProvider {
    fn propose(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>) {
        // Never waits: a keystroke during a write, or while one waits, gets
        // nothing from memory. Nor does one after a write that panicked.
        let shared = &*self.0.0;
        if shared.waiting.load(Ordering::Relaxed) == 0 {
            if let Ok(memory) = shared.memory.try_read() {
                memory.proposals(context, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::atomic::Ordering;
    use std::sync::mpsc;
    use std::thread;

    use katex_complete::{CandidateSource, CompletionRequest, Engine, EngineConfig};

    use super::SharedMemory;
    use crate::{Memory, MemoryConfig};

    const FORMULA: &str = "E = mc^2";

    fn filled() -> SharedMemory {
        let mut memory = Memory::new(MemoryConfig::default());
        memory.set_origin("1", [FORMULA]);
        SharedMemory::new(memory)
    }

    fn engine(memory: &SharedMemory) -> Engine {
        Engine::new(EngineConfig::default())
            .unwrap_or_else(|e| panic!("{e}"))
            .with_provider(Box::new(memory.provider()))
    }

    /// How many candidates of memory there are after `E = mc`.
    fn offered(engine: &Engine) -> usize {
        engine
            .complete(&CompletionRequest::new("E = mc", 6))
            .unwrap_or_else(|e| panic!("{e}"))
            .candidates
            .iter()
            .filter(|c| c.source == CandidateSource::Memory)
            .count()
    }

    fn poison(memory: &SharedMemory) {
        let result = catch_unwind(AssertUnwindSafe(|| {
            memory.write(|_| panic!("a write that fails"));
        }));
        assert!(result.is_err());
        assert!(memory.0.memory.is_poisoned());
    }

    #[test]
    fn a_waiting_write_keeps_the_provider_off_the_lock() {
        let memory = filled();
        let engine = engine(&memory);
        thread::scope(|scope| {
            // A read is held, so the write has to wait.
            let held = memory.0.memory.read();
            assert!(held.is_ok());
            let writer = scope.spawn(|| memory.write(|m| m.len()));
            while memory.0.waiting.load(Ordering::Relaxed) == 0 {
                thread::yield_now();
            }
            assert_eq!(offered(&engine), 0);
            drop(held);
            assert!(writer.join().is_ok());
        });
        assert_eq!(memory.0.waiting.load(Ordering::Relaxed), 0);
        assert_eq!(offered(&engine), 1);
    }

    #[test]
    fn a_keystroke_during_a_write_gets_nothing_and_does_not_wait() {
        let memory = filled();
        let engine = engine(&memory);
        assert_eq!(offered(&engine), 1);
        let (locked, is_locked) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        thread::scope(|scope| {
            let held = &memory;
            let writer = scope.spawn(move || {
                held.write(|_| {
                    let _ = locked.send(());
                    let _ = released.recv();
                });
            });
            assert!(is_locked.recv().is_ok());
            // This would hang if the provider waited.
            assert_eq!(offered(&engine), 0);
            assert!(format!("{memory:?}").contains("<locked>"));
            assert!(release.send(()).is_ok());
            assert!(writer.join().is_ok());
        });
        assert_eq!(offered(&engine), 1);
    }

    #[test]
    fn a_panic_in_a_write_empties_the_memory() {
        // Whichever call comes next.
        let memory = filled();
        let engine = engine(&memory);
        poison(&memory);
        assert_eq!(offered(&engine), 0);
        assert!(format!("{memory:?}").contains("<poisoned>"));
        assert!(memory.0.memory.is_poisoned());
        assert!(memory.read(Memory::is_empty));
        assert!(!memory.0.memory.is_poisoned());

        memory.write(|m| m.set_origin("1", [FORMULA]));
        assert_eq!(offered(&engine), 1);
        poison(&memory);
        assert_eq!(memory.write(|m| m.len()), 0);
        assert!(!memory.0.memory.is_poisoned());

        poison(&memory);
        let mut fresh = Memory::new(MemoryConfig::default());
        fresh.set_origin("2", [FORMULA]);
        memory.replace(fresh);
        assert!(!memory.0.memory.is_poisoned());
        assert_eq!(offered(&engine), 1);
    }
}
