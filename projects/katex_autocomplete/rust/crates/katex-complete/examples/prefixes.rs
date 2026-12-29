//! The producer of the prefix gate (design section 11): for every character
//! boundary of each source, one JSON line
//! `{prefix, display, accepted, completed}` for
//! `rust/oracle/check-prefixes.mjs`.
//!
//! ```sh
//! cargo run --release --example prefixes -- [--strict=error|default] [--display] [path ...]
//! ```
//!
//! A path is a file or a directory of `*.jsonl` files; standard input is read
//! without one. A line is either a JSON object with `source` and `display`, as
//! in the corpus and the fixtures, or plain source text, for which `--display`
//! applies. Fixtures with `"valid": false` or with a `strict` field for the
//! other setting are left out. Of a source that the grammar does not accept in
//! full, only the prefixes before the refused token are written; standard
//! error says how many sources that were.
//!
//! `accepted` is true if [`analyze`] finds nothing wrong and the closers are
//! complete; `completed` is the prefix with a partial word replaced, followed
//! by the suffix.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use katex_complete::grammar::{Grammar, Strictness, analyze, feed_source};
use katex_complete::{MathMode, PositionEncoding};

#[derive(Default)]
struct Counts {
    sources: usize,
    cut: usize,
    prefixes: usize,
    refused: usize,
}

fn main() -> io::Result<()> {
    let mut strictness = Strictness::Default;
    let mut display = false;
    let mut paths = Vec::new();
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--strict=error" => strictness = Strictness::Error,
            "--strict=default" => strictness = Strictness::Default,
            "--display" => display = true,
            flag if flag.starts_with("--") => {
                return Err(invalid(format!("unknown option {flag}")));
            }
            path => paths.push(PathBuf::from(path)),
        }
    }
    let grammars = [MathMode::Inline, MathMode::Display]
        .map(|mode| Grammar::new(mode, strictness, &[]).map_err(|e| invalid(format!("{e:?}"))));
    let [inline, block] = grammars;
    let grammars = [inline?, block?];

    let mut inputs = Vec::new();
    if paths.is_empty() {
        let mut text = String::new();
        io::stdin().read_to_string(&mut text)?;
        inputs.push(text);
    }
    for path in paths {
        if path.is_dir() {
            let mut files: Vec<_> = std::fs::read_dir(&path)?
                .filter_map(|entry| Some(entry.ok()?.path()))
                .filter(|file| file.extension().is_some_and(|e| e == "jsonl"))
                .collect();
            files.sort();
            for file in files {
                inputs.push(std::fs::read_to_string(file)?);
            }
        } else {
            inputs.push(std::fs::read_to_string(path)?);
        }
    }

    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut counts = Counts::default();
    for line in inputs.iter().flat_map(|text| text.lines()) {
        if line.trim().is_empty() {
            continue;
        }
        let (source, display) = match read_line(line, strictness) {
            Line::Skip => continue,
            Line::Json(source, display) => (source, display),
            Line::Plain => (line.to_owned(), display),
        };
        prefixes(
            &mut out,
            &mut counts,
            &grammars[usize::from(display)],
            &source,
            display,
        )?;
    }
    out.flush()?;
    eprintln!(
        "{strictness:?}: {} sources ({} only up to a refused token), {} prefixes, {} not accepted",
        counts.sources, counts.cut, counts.prefixes, counts.refused
    );
    Ok(())
}

fn prefixes(
    out: &mut impl Write,
    counts: &mut Counts,
    grammar: &Arc<Grammar>,
    source: &str,
    display: bool,
) -> io::Result<()> {
    let mut state = grammar.start();
    let end = match feed_source(&mut state, source) {
        Ok(()) if state.is_complete() => source.len(),
        Ok(()) => {
            counts.cut += 1;
            source.len()
        }
        Err(rejection) => {
            counts.cut += 1;
            rejection.span.start as usize
        }
    };
    counts.sources += 1;
    for at in (0..=end).filter(|&at| source.is_char_boundary(at)) {
        let prefix = &source[..at];
        let analysis = analyze(source, at, PositionEncoding::Utf8, grammar);
        let closers = analysis.closers();
        let accepted = analysis.diagnostics.is_empty() && closers.complete;
        let kept = closers
            .replace_partial
            .map_or(prefix, |span| &prefix[..span.start as usize]);
        counts.prefixes += 1;
        counts.refused += usize::from(!accepted);
        let mut line = String::from("{\"prefix\":");
        push_string(&mut line, prefix);
        line.push_str(if display {
            ",\"display\":true"
        } else {
            ",\"display\":false"
        });
        line.push_str(if accepted {
            ",\"accepted\":true,\"completed\":"
        } else {
            ",\"accepted\":false,\"completed\":"
        });
        push_string(&mut line, &[kept, &closers.suffix].concat());
        line.push('}');
        writeln!(out, "{line}")?;
    }
    Ok(())
}

fn invalid(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

enum Line {
    /// A fixture that does not apply.
    Skip,
    /// The source and whether it is display math.
    Json(String, bool),
    /// Not a record: the line is the source.
    Plain,
}

fn read_line(line: &str, strictness: Strictness) -> Line {
    if !line.starts_with("{\"") {
        return Line::Plain;
    }
    let Some(source) = field(line, "source").and_then(string) else {
        return Line::Plain;
    };
    let other = match strictness {
        Strictness::Default => "error",
        Strictness::Error => "default",
    };
    let strict = field(line, "strict").and_then(string);
    if field(line, "valid").is_some_and(|v| v.starts_with("false"))
        || strict.is_some_and(|s| s == other)
    {
        return Line::Skip;
    }
    let display = field(line, "display").is_some_and(|v| v.starts_with("true"));
    Line::Json(source, display)
}

/// What follows the key `name`. Quotes inside a source are escaped, so this
/// cannot match in one.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let key = format!("\"{name}\":");
    let at = line.find(&key)? + key.len();
    Some(line[at..].trim_start())
}

/// The JSON string at the start of `text`.
fn string(text: &str) -> Option<String> {
    let mut chars = text.strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'f' => out.push('\u{c}'),
                'b' => out.push('\u{8}'),
                'u' => {
                    let mut code = unit(&mut chars)?;
                    if (0xD800..0xDC00).contains(&code) {
                        chars.next();
                        chars.next();
                        let low = unit(&mut chars)?.checked_sub(0xDC00)?;
                        code = 0x1_0000 + ((code - 0xD800) << 10) + low;
                    }
                    out.push(char::from_u32(code)?);
                }
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
}

/// The four hex digits of a `\u` escape.
fn unit(chars: &mut std::str::Chars<'_>) -> Option<u32> {
    let digits: String = chars.by_ref().take(4).collect();
    u32::from_str_radix(&digits, 16).ok()
}

fn push_string(json: &mut String, text: &str) {
    json.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                json.push('\\');
                json.push(c);
            }
            '\n' => json.push_str("\\n"),
            '\r' => json.push_str("\\r"),
            '\t' => json.push_str("\\t"),
            c if c < ' ' => {
                use std::fmt::Write as _;
                let _ = write!(json, "\\u{:04x}", u32::from(c));
            }
            c => json.push(c),
        }
    }
    json.push('"');
}
