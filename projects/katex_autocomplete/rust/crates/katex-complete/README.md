# katex-complete

Grammar-aware completion and checking for KaTeX math. It reads a formula up to
the caret, knows which commands, arguments and environments are open there, and
offers only what the grammar accepts. It is written against KaTeX 0.19.1 and
does not run KaTeX: no JavaScript, no I/O. It is not affiliated with the KaTeX project.

It does not render math, and it does not predict ordinary letters: after
`f(x) = ` it offers nothing. A host can add such guesses of its own as a
[provider](#providers).

It is not on crates.io yet and the name is a placeholder. Until then:

```toml
[dependencies]
katex-complete = { git = "https://github.com/arewecoding/on-device-autocomplete-research" }
```

## Quick start

```rust
use katex_complete::{CheckRequest, CompletionRequest, Engine, EngineConfig};

fn main() -> Result<(), katex_complete::MacroError> {
    let engine = Engine::new(EngineConfig::default())?;

    // The caret is after `\fr`, 10 bytes in.
    let response = engine.complete(&CompletionRequest::new(r"f(x) = \fr", 10))?;
    let first = &response.candidates[0];
    assert_eq!(first.edit.new_text, r"\frac{}{}");
    assert_eq!((first.edit.range.start, first.edit.range.end), (7, 10));
    assert!(response.preselect); // Enter may accept it.

    assert!(!engine.check(&CheckRequest::new(r"\frac{1}"))?.is_valid());
    Ok(())
}
```

Build one `Engine` and keep it: it compiles the grammar, is `Send + Sync`, and
no request changes it.

## Positions and modes

Positions are UTF-8 bytes unless a request asks for
`PositionEncoding::Utf16`, as JavaScript and the Language Server Protocol count.
The response uses the request's encoding. Math is inline unless the request says
`MathMode::Display`, which allows `align`, `\tag` and the like.

A candidate is an edit and a list of tab stops. `Candidate::lsp_snippet` writes
it as an LSP snippet. `response.close` holds what closes the innermost open
construct, apart from the list.

## Host macros

```rust
use katex_complete::{CheckRequest, Engine, EngineConfig, Macro};

fn main() -> Result<(), katex_complete::MacroError> {
    let config = EngineConfig::default().with_macros(vec![Macro::new(r"\RR", r"\mathbb{R}")]);
    let engine = Engine::new(config)?;
    assert!(engine.check(&CheckRequest::new(r"x \in \RR"))?.is_valid());
    Ok(())
}
```

## Strictness and definitions

`Strictness` follows KaTeX's `strict` setting: the default is `"warn"`, and
`Strictness::Error` also refuses what KaTeX only warns about. `Definitions`
says whether a formula may define macros with `\def`, `\newcommand` and the
like: they are allowed, as in KaTeX, unless it is `Definitions::Refuse`.

```rust
use katex_complete::{CheckRequest, Definitions, Engine, EngineConfig, Strictness};

fn main() -> Result<(), katex_complete::MacroError> {
    let lenient = Engine::new(EngineConfig::default())?;
    let strict = Engine::new(
        EngineConfig::default()
            .with_strictness(Strictness::Error)
            .with_definitions(Definitions::Refuse),
    )?;

    // A Unicode letter in math, and a definition.
    for source in ["é", r"\def\a{x}"] {
        assert!(lenient.check(&CheckRequest::new(source))?.is_valid());
        assert!(!strict.check(&CheckRequest::new(source))?.is_valid());
    }
    Ok(())
}
```

## Providers

A `CandidateProvider` adds proposals of the host's own: the engine validates and
ranks them with the built-in ones. `Engine::complete_with` takes proposals that
were computed elsewhere, such as by a slow model, and `Engine::context` gives an
owned copy of what a provider sees, for another thread.
[`katex-complete-memory`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/rust/crates/katex-complete-memory/README.md)
is a provider that offers formulas written before.

## Grammar and token mask

The `grammar` module is the layer below the engine: feed it terminals, ask what
may follow, and close what is open. `Vocabulary::mask` says which tokens of a
fixed vocabulary may come next, for a decoder that must only write valid math.

```rust
use katex_complete::grammar::{TokenMask, Vocabulary, feed_source};
use katex_complete::{Grammar, MathMode, Strictness};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let grammar = Grammar::new(MathMode::Inline, Strictness::default(), &[])?;
    let vocabulary = Vocabulary::new(&grammar, &["{", "}", "x", r"\frac"])?;
    let mut state = grammar.start();
    let mut mask = TokenMask::default();

    vocabulary.mask(&state, &mut mask);
    assert!(mask.allowed(2), "x may start a formula");
    assert!(!mask.allowed(1), "there is nothing to close");

    feed_source(&mut state, "{x").map_err(|rejected| format!("{rejected:?}"))?;
    vocabulary.mask(&state, &mut mask);
    assert!(mask.allowed(1), "now there is");
    Ok(())
}
```

## Features

Both are off by default.

- `serde`: serialization of requests, responses and results, with camelCase
  names.
- `host`: the requests and engine options that a JavaScript host sends, in the
  `host` module. It turns on `serde`.

## Versions

It needs Rust 1.85. Before 1.0 a breaking change raises the minor version, and
the `grammar::vocab` types (`Vocabulary`, `TokenMask`, `DenySet`) and the
catalog's types may change in any minor version. Ranking and scores are not part
of the API.

## License

Apache-2.0 AND MIT. The lexer reimplements KaTeX's `Lexer.ts`, which is under
the MIT license; see
[the notices](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/THIRD_PARTY_NOTICES.md) and
[LICENSE](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/LICENSE).
