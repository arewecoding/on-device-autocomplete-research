//! Robustness of the lexer: it never panics and its tokens cover the input.

use std::path::Path;

use katex_complete::{PositionEncoding, Token, TokenKind, next_token};

fn check(source: &str) {
    for percent_is_literal in [false, true] {
        let mut at = 0;
        while let Some(token) = next_token(source, at, percent_is_literal) {
            check_token(source, at, &token);
            at = token.span.end as usize;
        }
        assert_eq!(at, source.len(), "{source:?}");
    }
    // Every starting byte, including ones inside a character.
    for at in 0..=source.len() + 1 {
        if let Some(token) = next_token(source, at, false) {
            let _ = token.terminal();
        }
    }
}

fn check_token(source: &str, at: usize, token: &Token<'_>) {
    let (start, end) = (token.span.start as usize, token.span.end as usize);
    assert_eq!(start, at, "{source:?}");
    assert!(end > start, "{source:?}");
    let spanned = &source[start..end];
    if token.kind == TokenKind::ControlWord {
        assert_eq!(
            token.text,
            spanned.trim_end_matches([' ', '\r', '\n', '\t'])
        );
    } else {
        assert_eq!(token.text, spanned);
    }
    let _ = token.terminal();
}

/// The `"input"` strings of the generated catalog, unescaped.
fn corpus() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../packages/katex-language-profile/data/katex-catalog.json");
    let json = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    json.split("\"input\": \"").skip(1).map(unescape).collect()
}

/// Reads a JSON string body up to its closing quote.
fn unescape(body: &str) -> String {
    let mut chars = body.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return out,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('u') => {
                    let code: String = chars.by_ref().take(4).collect();
                    let code = u32::from_str_radix(&code, 16).ok();
                    out.extend(code.and_then(char::from_u32));
                }
                other => out.extend(other),
            },
            _ => out.push(c),
        }
    }
    panic!("unterminated JSON string");
}

/// A small deterministic generator (xorshift64).
struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % bound as u64).unwrap_or(0)
    }
}

#[test]
fn every_truncation_of_the_corpus() {
    let corpus = corpus();
    assert!(corpus.len() > 500, "only {} examples", corpus.len());
    for source in &corpus {
        let bytes = source.as_bytes();
        for end in 0..=bytes.len() {
            // Cuts inside a character become U+FFFD.
            check(&String::from_utf8_lossy(&bytes[..end]));
        }
        for (start, _) in source.char_indices() {
            check(&source[start..]);
        }
    }
}

#[test]
fn random_bytes() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    for _ in 0..20_000 {
        let bytes: Vec<u8> = (0..random.below(40))
            .map(|_| u8::try_from(random.below(256)).unwrap_or(0))
            .collect();
        check(&String::from_utf8_lossy(&bytes));
    }
}

#[test]
fn random_tricky_characters() {
    let pieces = [
        "\\",
        "verb",
        "v",
        "*",
        "|",
        "%",
        "\n",
        "\r",
        "\t",
        " ",
        "a",
        "@",
        "1",
        "{",
        "}",
        "^",
        "_",
        "&",
        "#",
        "\u{0}",
        "\u{301}",
        "\u{e9}",
        "\u{2028}",
        "\u{e000}",
        "\u{ffff}",
        "\u{1f600}",
    ];
    let mut random = Random(0x2545_f491_4f6c_dd1d);
    for _ in 0..50_000 {
        let source: String = (0..random.below(16))
            .map(|_| pieces[random.below(pieces.len())])
            .collect();
        check(&source);
    }
}

#[test]
fn utf16_positions_of_tokens_round_trip() {
    let source = "\\text{\u{1d465}\u{301}} \u{1f600}% \u{4e2d}\n\\alpha";
    let mut at = 0;
    while let Some(token) = next_token(source, at, false) {
        let units = PositionEncoding::Utf16.from_byte(source, at);
        assert_eq!(units, source[..at].encode_utf16().count());
        assert_eq!(PositionEncoding::Utf16.to_byte(source, units), at);
        at = token.span.end as usize;
    }
}
