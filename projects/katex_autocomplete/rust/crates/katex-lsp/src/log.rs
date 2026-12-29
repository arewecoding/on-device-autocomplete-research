//! The logger (`window/logMessage`, stderr) and the panic hook (design 12).
//! No message ever holds document or formula text.

use std::any::Any;
use std::io::{self, Write};

use crossbeam_channel::Sender;
use lsp_server::{Message, Notification};

use crate::protocol::MessageParams;

/// How much is logged; the values are those of `MessageType`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    Error = 1,
    #[default]
    Warn = 2,
    Info = 3,
    Debug = 4,
}

/// Writes to stderr until [`connect`](Self::connect), then to the client.
#[derive(Default)]
pub(crate) struct Logger {
    level: Level,
    client: Option<Sender<Message>>,
}

impl Logger {
    /// Sends to the client from now on: call it once `initialize` is answered.
    pub(crate) fn connect(&mut self, client: Sender<Message>) {
        self.client = Some(client);
    }

    pub(crate) fn set_level(&mut self, level: Level) {
        self.level = level;
    }

    /// Logs `message` if `level` is within the set level. Never pass document
    /// or formula text, or an error string of lsp-server or serde.
    pub(crate) fn log(&self, level: Level, message: &str) {
        if level <= self.level {
            self.send("window/logMessage", level, message);
        }
    }

    /// A `window/showMessage` warning, whatever the set level. Before
    /// [`connect`](Self::connect) it goes to stderr.
    pub(crate) fn show_warning(&self, message: &str) {
        self.send("window/showMessage", Level::Warn, message);
    }

    fn send(&self, method: &str, level: Level, message: &str) {
        if let Some(client) = &self.client {
            let params = MessageParams {
                kind: level as u8,
                message: message.to_owned(),
            };
            let note = Notification::new(method.to_owned(), params);
            // A writer that is gone is for the loop to find.
            let _ = client.send(note.into());
        } else {
            // Nothing is left to do if stderr is closed.
            let _ = writeln!(io::stderr().lock(), "katex-lsp: {message}");
        }
    }
}

/// Installs a panic hook that writes where the panic was, and its message only
/// if that is a constant or `KATEX_LSP_DEBUG_PANICS=1` is set: a formatted
/// message can quote document text.
#[doc(hidden)]
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let (file, line) = info
            .location()
            .map_or(("?", 0), |at| (at.file(), at.line()));
        let debug = std::env::var_os("KATEX_LSP_DEBUG_PANICS").is_some_and(|v| v == "1");
        let report = panic_report(file, line, info.payload(), debug);
        // Nothing is left to do if stderr is closed.
        let _ = writeln!(io::stderr().lock(), "{report}");
    }));
}

/// The line of the panic hook.
fn panic_report(file: &str, line: u32, payload: &dyn Any, debug: bool) -> String {
    let constant = payload.downcast_ref::<&'static str>().copied();
    let message = constant.or_else(|| {
        let formatted = payload.downcast_ref::<String>();
        formatted.filter(|_| debug).map(String::as_str)
    });
    match message {
        Some(message) => format!("katex-lsp: panic at {file}:{line}: {message}"),
        None => format!("katex-lsp: panic at {file}:{line}"),
    }
}

#[cfg(test)]
mod tests {
    use std::any::Any;

    use crossbeam_channel::{Receiver, unbounded};
    use lsp_server::Message;
    use serde_json::{Value, json};

    use super::{Level, Logger, panic_report};

    fn sent(receiver: &Receiver<Message>) -> Vec<(String, Value)> {
        let notes = receiver.try_iter().filter_map(|message| match message {
            Message::Notification(note) => Some((note.method, note.params)),
            _ => None,
        });
        notes.collect()
    }

    #[test]
    fn the_level_filters_and_a_warning_is_always_shown() {
        let (sender, receiver) = unbounded();
        let mut logger = Logger::default();
        logger.connect(sender);
        logger.log(Level::Info, "hidden");
        logger.log(Level::Error, "error");
        logger.log(Level::Warn, "warn");
        logger.set_level(Level::Error);
        logger.log(Level::Warn, "hidden");
        logger.show_warning("shown");
        logger.set_level(Level::Debug);
        logger.log(Level::Debug, "debug");
        let note = |method: &str, kind: u8, message: &str| {
            let params = json!({"type": kind, "message": message});
            (method.to_owned(), params)
        };
        assert_eq!(
            sent(&receiver),
            [
                note("window/logMessage", 1, "error"),
                note("window/logMessage", 2, "warn"),
                note("window/showMessage", 2, "shown"),
                note("window/logMessage", 4, "debug"),
            ]
        );
    }

    #[test]
    fn a_closed_client_is_ignored() {
        let (sender, receiver) = unbounded();
        drop(receiver);
        let mut logger = Logger::default();
        logger.connect(sender);
        logger.log(Level::Error, "gone");
        logger.show_warning("gone");
    }

    #[test]
    fn a_formatted_panic_message_is_not_printed() {
        const CANARY: &str = "KATEX-CANARY-7f3a";
        let payload = |run: fn()| -> Box<dyn Any + Send> {
            std::panic::catch_unwind(run).expect_err("it panics")
        };
        let formatted = payload(|| {
            let text = std::hint::black_box(CANARY);
            panic!("bad formula {text}");
        });
        let quiet = panic_report("a.rs", 7, &*formatted, false);
        assert_eq!(quiet, "katex-lsp: panic at a.rs:7");
        assert!(panic_report("a.rs", 7, &*formatted, true).contains(CANARY));
        let constant = payload(|| panic!("a constant"));
        assert_eq!(
            panic_report("a.rs", 7, &*constant, false),
            "katex-lsp: panic at a.rs:7: a constant"
        );
    }
}
