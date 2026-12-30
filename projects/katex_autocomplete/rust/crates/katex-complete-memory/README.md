# katex-complete-memory

Remembered formulas as completion candidates for
[`katex-complete`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/rust/crates/katex-complete/README.md). Your app says which formulas each place in
its notes holds; while a formula is typed again, the engine offers the rest of
it. It does not learn a model, it does not rewrite text before the caret, and it
is not published. It is not affiliated with the KaTeX project. The design is
[`rust-memory-design.md`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/docs/rust-memory-design.md).

The crate does no I/O, reads no clock, logs nothing and uses no database. It
needs Rust 1.85 and builds for `wasm32-unknown-unknown`.

## Use

```rust
use katex_complete::{CandidateSource, CompletionRequest, Engine, EngineConfig};
use katex_complete_memory::{FormulaId, Memory, MemoryConfig, SharedMemory};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let memory = SharedMemory::new(Memory::new(MemoryConfig::default()));
    let engine = Engine::new(EngineConfig::default())?.with_provider(Box::new(memory.provider()));

    // What one place in the notes holds now. The key is yours; it is opaque here.
    memory.write(|m| m.set_origin("note-1/block-1", [r"E = mc^2"]));

    let source = "E = mc";
    let response = engine.complete(&CompletionRequest::new(source, 6))?;
    let candidate = &response.candidates[0];
    assert_eq!(candidate.source, CandidateSource::Memory);
    assert_eq!(candidate.edit.new_text, "^2");
    assert!(!response.preselect);

    // When the user accepts it.
    if let Some(id) = candidate.data.as_deref().and_then(FormulaId::from_data) {
        memory.write(|m| m.accepted(id));
    }
    Ok(())
}
```

`set_origin` replaces everything the origin held, so call it with all the
formulas of that place each time, and with an empty list when the place is
deleted. A formula is forgotten when no origin holds it. `remove_origin`,
`retain_origins` and `clear` also forget.

### When it offers something

- Only what continues the formula typed so far, token by token from its start.
  Spaces that KaTeX ignores do not matter; `x^2` and `x^{2}` differ.
- With the caret before closers, as after auto-pairing, the offer replaces them
  only if the remembered formula has them: in `\sigma(x‸))`, with `‸` the caret,
  a formula with one `)` for the two is not offered.
- While typing (`Automatic`), after a few tokens (`E = mc`, `\int_0`), one
  offer. On request (`Invoked`), up to three, also for a half-typed command.
- Never preselected, so Enter does not insert a formula by accident. Show it as
  you like: `candidate.source` is `Memory`, its kind `Formula`, its detail
  "from your notes".
- Formulas that are very short, hold a `%` comment or a macro definition, or are
  over 2,000 bytes are not kept. `set_origin` returns counts of what it skipped.

### Saving and loading

With the `serde` feature, `Memory::snapshot` gives a value to serialize and
`Memory::restore` reads it back. Where to write it, and whether to, is yours.

```rust
#[cfg(feature = "serde")]
use katex_complete_memory::{Memory, MemoryConfig, SharedMemory, Snapshot, SnapshotHeader};

#[cfg(feature = "serde")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let memory = SharedMemory::new(Memory::new(MemoryConfig::default()));
    memory.write(|m| m.set_origin("note-1/block-1", [r"E = mc^2"]));

    let bytes = serde_json::to_vec(&memory.read(Memory::snapshot))?;

    // Read the header first: a newer version is refused before a full parse.
    serde_json::from_slice::<SnapshotHeader>(&bytes)?.check()?;
    let snapshot: Snapshot = serde_json::from_slice(&bytes)?;
    let (restored, _skipped) = Memory::restore(snapshot, MemoryConfig::default())?;
    memory.replace(restored);
    assert_eq!(memory.read(Memory::len), 1);
    Ok(())
}

#[cfg(not(feature = "serde"))]
fn main() {}
```

Ids given before a restore or a replace are not valid after it. If `check` or
`restore` says `UnsupportedVersion`, leave the file as it is. A host that keeps
memory across restarts must also forget notes that were deleted or changed
outside it; see [the Lattice guide](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/docs/lattice-integration.md),
section 7.

## Privacy

The formulas are the user's own text.

- No error, count, report or `Debug` output of this crate holds a formula or
  an origin key.
- `Candidate`, `Proposal` and `CompletionResponse` of `katex-complete` derive
  `Debug` **with** the text. Never format them, a snapshot or a deserializer's
  error into a log: a `serde_json` error can quote the file. Report only what
  `serde_json::Error::classify` returns.
- Do not log panic payloads: a panic in a slice of the source quotes it.
- A snapshot is plain text.

## Cost

The budget for the p99 of one `complete` is 1 ms at 200 characters and 5 ms at
4,000. Measured on 2026-12-30 on one Windows 11 laptop with up to 50,000
synthetic records, it is met in the ordinary cases and missed in these:

| Case | p99 | Budget |
| ---- | --- | ------ |
| `Invoked`, 200 characters or fewer, 10,000 records or more | up to about 1.7 ms | 1 |
| 4,000 characters that match no record | about 5 to 9 ms (2.5 ms without memory) | 5 |
| Thousands of records share a long typed start | 1 to 4 ms at 200 characters, 5 to 20 ms at 1,856 | 1, 5 |
| Closers after the caret, thousands of records share a start | about 1 to 3 ms with records of 200 bytes, 5 to 14 ms with 1,856 | 1, 5 |

A memory of 50,000 formulas of about 100 bytes (4.9 MB of text) grew the process
by about 61 MB of private bytes, 1.2 KB a formula
([`examples/ram.rs`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/rust/crates/katex-complete-memory/examples/ram.rs)).
The cases are described at the top of `benches/recall.rs`; `cargo bench -p
katex-complete-memory` runs [the benchmark](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/rust/crates/katex-complete-memory/benches/recall.rs).

## Owner evaluation

How often memory would have helped on your own notes, as counts. It reads the
Markdown files of a folder, prints fixed lines with integers and closed ids, none
of your text, and writes no file. Only the owner of the notes runs it. From `projects/katex_autocomplete`, in PowerShell:

```powershell
$env:KATEX_NOTES_DIR = "<your notes folder>"
node rust/oracle/memory-notes.mjs
node rust/oracle/memory-notes.mjs --folder "<top-level folder>"
Remove-Item Env:KATEX_NOTES_DIR
```

Run it with `node`, not through `npm run`, whose banner prints the folder name.
It exits with status 1 if a safety counter is not 0. `npm run memory:eval:selftest`
checks the script on a synthetic folder.

## Tests

From `rust/`:

```sh
cargo test -p katex-complete-memory --all-features
```

Without `--all-features` the snapshot tests do not run. Four long tests are
ignored by default; in release they take 3 to 5 minutes:

```sh
cargo test --release -p katex-complete-memory --all-features --test properties --test fuzz -- --ignored
```

The comparison with
KaTeX is `npm run oracle:memory`, from the project root.

Licensed under Apache-2.0 (see [LICENSE](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/LICENSE)).
