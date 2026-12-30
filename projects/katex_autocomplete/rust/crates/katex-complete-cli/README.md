# katex-complete-cli

The `katex-complete` command: the engine of
[`katex-complete`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/rust/crates/katex-complete/README.md) on the command
line, for debugging and scripts. Each command prints one JSON object with
`schemaVersion` 1. It is not published to crates.io. It is not affiliated with
the KaTeX project.

It needs Rust 1.85. From `projects/katex_autocomplete/rust`, install the
`katex-complete` binary:

```sh
cargo install --path crates/katex-complete-cli --locked
```

Or run it without installing:

```sh
cargo run -p katex-complete-cli -- complete 'f(x) = \fr'
cargo run -p katex-complete-cli -- analyze '\left( \frac{a}{b} '
cargo run -p katex-complete-cli -- check '\frac{1}'
```

| Command    | Prints                          |
| ---------- | ------------------------------- |
| `complete` | the candidates at the cursor    |
| `analyze`  | the grammar state at the cursor |
| `check`    | the errors of a whole formula   |

The cursor is at the end, at a `‸` (U+2038) in the formula, or at
`--cursor N`. Positions are UTF-8 bytes unless `--encoding utf16` is given.

| Option                    | Meaning                                            |
| ------------------------- | -------------------------------------------------- |
| `--cursor N`              | the cursor (`complete`, `analyze`)                 |
| `--selection A:B`         | the selection (`complete`)                         |
| `--encoding utf8\|utf16`  | how positions are counted (default `utf8`)         |
| `--display`               | display math (default inline)                      |
| `--strict default\|error` | KaTeX's `strict` setting                           |
| `--max N`                 | the most candidates (`complete`, default 5)        |
| `--invoked`               | completion was asked for, not typed (`complete`)   |
| `--macro NAME=EXPANSION`  | a host macro, such as `\RR=\mathbb{R}`; repeatable |
| `--refuse-definitions`    | refuse `\def`, `\newcommand` and the like          |
| `--stdin`                 | read the formula from stdin                        |
| `--request-json`          | read a completion request from stdin (`complete`)  |
| `-h`, `--help`            | print the help                                     |

`complete --request-json` takes the request of the library as JSON, with
camelCase names; `source` and `selection` are required. Of the options, only
`--strict`, `--macro` and `--refuse-definitions` go with it.

```sh
echo '{"source":"\\fr","selection":{"start":3,"end":3}}' |
  cargo run -p katex-complete-cli -- complete --request-json
```

The exit status is 0, 1 if `check` found errors, or 2 for a usage or macro
error.

Apache-2.0 (see [LICENSE](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/LICENSE)).
