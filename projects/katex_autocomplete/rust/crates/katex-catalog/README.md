# katex-complete-catalog

Tables of the commands, symbols, macros and environments that KaTeX 0.19.1
accepts, as static Rust data with no dependencies. It is the data behind
[`katex-complete`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/rust/crates/katex-complete/README.md); use that crate to
complete or check a formula. It is not affiliated with the KaTeX project.

It is not on crates.io yet, and the name is not reserved.

```rust
use katex_complete_catalog::{command, commands_with_prefix, environment};

let frac = command(r"\frac").expect("KaTeX has \\frac");
assert_eq!(frac.required_args().len(), 2);
assert!(frac.facts.operand.math);
assert!(command(r"\fooo").is_none());

assert!(commands_with_prefix(r"\fra").iter().any(|c| c.name == r"\frac"));
assert!(environment("pmatrix").is_some());
```

## What is in it

The tables are generated from KaTeX's own source: argument types, modes,
environments, delimiters, literal characters and the macros named by a
character (such as `~`), joined with completion data. Every table is sorted by
name, so lookups are binary searches and all commands that share a prefix form
one slice.

The facts a grammar needs that KaTeX's tables do not state, such as which
commands can be an unbraced superscript, are probed against KaTeX itself with
`trust: false`: see `GrammarFacts`, the column, tag and `\cr` fields of
`Environment`, and the code point lookups such as `is_math_char`.

Plain fields and free functions describe `strict: "error"`. What KaTeX's default
setting additionally accepts is asked for with a `Strictness`:
`Command::facts_for`, `Environment::max_columns_for`,
`CharacterMacro::for_strictness` and the methods of `Strictness`.

## Features

`serde` (off by default): serialization of the types that `katex-complete`
re-exports.

## Versions

It needs Rust 1.85. Before 1.0 the types may change in any minor version, and a
new pinned KaTeX version is a minor version.

## License

Apache-2.0 AND MIT. The tables are derived from KaTeX, which is under the MIT
license; see [the notices](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/THIRD_PARTY_NOTICES.md) and
[LICENSE](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/LICENSE).

The tables are regenerated in [the repository](https://github.com/arewecoding/on-device-autocomplete-research) with
`npm run grammar:rust`.
