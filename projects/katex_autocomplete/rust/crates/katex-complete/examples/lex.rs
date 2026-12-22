//! Prints the tokens of each input line as one JSON line, to compare them with
//! `KaTeX`'s lexer.
//!
//! Each line of standard input is one source string as the hex of its UTF-8
//! bytes, so it may contain any character. Pass `--percent-literal` to lex `%`
//! as an ordinary character.

use std::fmt::Write as _;
use std::io::{self, BufRead, Write};

use katex_complete::{TokenKind, next_token};

fn main() -> io::Result<()> {
    let percent_is_literal = std::env::args().any(|arg| arg == "--percent-literal");
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let source = decode(line?.trim())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "expected hex of UTF-8"))?;
        writeln!(out, "{}", tokens_json(&source, percent_is_literal))?;
    }
    out.flush()
}

fn decode(hex: &str) -> Option<String> {
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    String::from_utf8(bytes).ok()
}

/// `[[kind, start, end, text], ...]` with byte offsets.
fn tokens_json(source: &str, percent_is_literal: bool) -> String {
    let mut json = String::from("[");
    let mut at = 0;
    while let Some(token) = next_token(source, at, percent_is_literal) {
        if at > 0 {
            json.push(',');
        }
        let kind = match token.kind {
            TokenKind::Comment { terminated: false } => "OpenComment".to_owned(),
            TokenKind::Comment { .. } => "Comment".to_owned(),
            TokenKind::Verb { terminated: false } => "OpenVerb".to_owned(),
            TokenKind::Verb { .. } => "Verb".to_owned(),
            other => format!("{other:?}"),
        };
        let _ = write!(json, "[\"{kind}\",{},{},", token.span.start, token.span.end);
        push_string(&mut json, token.text);
        json.push(']');
        at = token.span.end as usize;
    }
    json.push(']');
    json
}

fn push_string(json: &mut String, text: &str) {
    json.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                json.push('\\');
                json.push(c);
            }
            '\0'..='\u{1f}' => {
                let _ = write!(json, "\\u{:04x}", u32::from(c));
            }
            _ => json.push(c),
        }
    }
    json.push('"');
}
