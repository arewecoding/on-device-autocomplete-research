//! Ranged `didChange` through the server, in every position encoding: after
//! each edit the document publishes and completes as one opened with the same
//! text. The analysis itself is compared field by field in the unit tests of
//! `document.rs`.
// Owned JSON reads better in calls.
#![allow(clippy::needless_pass_by_value)]

mod common;

use serde_json::{Value, json};

use common::{Client, snippet_client};

const EDITED: &str = "file:///c%3A/notes/edited.md";
const FRESH: &str = "file:///c%3A/notes/fresh.md";

/// The position of a byte, counted from the start of the text. The byte is not
/// between a `\r` and its `\n`.
fn position(text: &str, byte: usize, encoding: &str) -> Value {
    let before = &text[..byte];
    let line = before.replace("\r\n", "\n").matches(['\n', '\r']).count();
    let start = before.rfind(['\n', '\r']).map_or(0, |at| at + 1);
    let tail = &before[start..];
    let character = match encoding {
        "utf-8" => tail.len(),
        "utf-16" => tail.encode_utf16().count(),
        _ => tail.chars().count(),
    };
    json!({"line": line, "character": character})
}

/// The published diagnostics, without what names the document.
fn diagnostics(client: &mut Client) -> Value {
    let mut published = client.publication()["diagnostics"].take();
    for one in published.as_array_mut().expect("a list") {
        if let Some(related) = one.get_mut("relatedInformation") {
            related[0]["location"]["uri"] = Value::Null;
        }
    }
    published
}

/// A position that the server reads as `byte`: at times one inside the
/// character there, or past the end of the line, which round down to it.
fn loose(text: &str, byte: usize, encoding: &str, past: bool) -> Value {
    let mut at = position(text, byte, encoding);
    let next = text[byte..].chars().next();
    let inside = match encoding {
        "utf-8" => next.is_some_and(|next| next.len_utf8() > 1),
        "utf-16" => next.is_some_and(|next| next.len_utf16() > 1),
        _ => false,
    };
    let added = match next {
        None | Some('\n' | '\r') if past => 99,
        _ => u64::from(inside && past),
    };
    at["character"] = json!(at["character"].as_u64().expect("set") + added);
    at
}

/// The first byte at or after `at` that starts a character and does not split
/// a `\r\n`.
fn boundary(text: &str, mut at: usize) -> usize {
    while !text.is_char_boundary(at) || (text[..at].ends_with('\r') && text[at..].starts_with('\n'))
    {
        at += 1;
    }
    at
}

#[test]
fn ranged_changes_end_as_a_fresh_document() {
    const PIECES: [&str; 17] = [
        "a",
        " ",
        "\n",
        "\n\n",
        "\r",
        "\r\n",
        "\r\n\r\n",
        "$",
        "$$",
        "\\[",
        "\\]",
        "{",
        "}",
        "```\n",
        "> ",
        "\u{e9}",
        "\u{1d465}",
    ];
    for encoding in ["utf-8", "utf-16", "utf-32"] {
        let mut client = Client::new(snippet_client(encoding), Value::Null);
        let mut text = "Text \u{1d465} $x^$ here.\n\n$$\n\\frac{a}{b}\n$$\n\n".repeat(8);
        client.open(EDITED, "markdown", 1, &text);
        diagnostics(&mut client);
        // Xorshift.
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut below = |bound: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            usize::try_from(state % bound as u64).expect("small")
        };
        for version in 2..200 {
            // Up to three changes, each counted after the one before, at times
            // with the whole text among them.
            let changes: Vec<Value> = (0..=below(3))
                .map(|_| {
                    if below(12) == 0 {
                        text.push_str(PIECES[below(PIECES.len())]);
                        return json!({"text": text});
                    }
                    let start = boundary(&text, below(text.len() + 1));
                    let end = boundary(&text, (start + [0, 0, 1, 5][below(4)]).min(text.len()));
                    let new = PIECES[below(PIECES.len())];
                    let range = json!({"start": loose(&text, start, encoding, below(4) == 0),
                        "end": loose(&text, end, encoding, below(4) == 0)});
                    text.replace_range(start..end, new);
                    json!({"range": range, "text": new})
                })
                .collect();
            client.changes(EDITED, version, Value::Array(changes));
            let edited = diagnostics(&mut client);
            client.open(FRESH, "markdown", 1, &text);
            assert_eq!(edited, diagnostics(&mut client), "{encoding} {text:?}");

            let at = position(&text, boundary(&text, below(text.len() + 1)), encoding);
            let line = u32::try_from(at["line"].as_u64().expect("a line")).expect("small");
            let character = u32::try_from(at["character"].as_u64().expect("set")).expect("small");
            assert_eq!(
                client.complete(EDITED, line, character, Value::Null),
                client.complete(FRESH, line, character, Value::Null),
                "{encoding} {text:?} {at}"
            );
        }
    }
}
