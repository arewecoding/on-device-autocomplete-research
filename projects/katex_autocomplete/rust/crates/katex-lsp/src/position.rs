//! Line index, position encodings and the ranged-change applier (design 6.3).

use katex_complete::PositionEncoding;

use crate::protocol::{ContentChange, Position};
use crate::regions::Edit;

/// How the `character` of a position is counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Encoding {
    Utf8,
    #[default]
    Utf16,
    Utf32,
}

impl Encoding {
    /// The protocol's name.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "utf-8",
            Self::Utf16 => "utf-16",
            Self::Utf32 => "utf-32",
        }
    }

    /// The byte offset in `line` of a `character`, clamped to the length and
    /// rounded down to a character boundary.
    fn byte_in(self, line: &str, character: usize) -> usize {
        match self {
            Self::Utf8 => PositionEncoding::Utf8.to_byte(line, character),
            Self::Utf16 => PositionEncoding::Utf16.to_byte(line, character),
            Self::Utf32 => line
                .char_indices()
                .nth(character)
                .map_or(line.len(), |(byte, _)| byte),
        }
    }

    /// The `character` of a byte offset in `line`, clamped and rounded down in
    /// the same way.
    fn character_at(self, line: &str, byte: usize) -> usize {
        match self {
            Self::Utf8 => PositionEncoding::Utf8.from_byte(line, byte),
            Self::Utf16 => PositionEncoding::Utf16.from_byte(line, byte),
            Self::Utf32 => {
                let byte = PositionEncoding::Utf8.from_byte(line, byte);
                line.get(..byte).unwrap_or_default().chars().count()
            }
        }
    }
}

/// The byte offsets of the line starts of one text. Every method takes the
/// same text that the index was built from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    /// Lines end at `\n`, `\r\n`, and a `\r` not followed by `\n`.
    pub(crate) fn new(text: &str) -> Self {
        let bytes = text.as_bytes();
        let mut starts = vec![0];
        for (at, &byte) in bytes.iter().enumerate() {
            let ends_line = byte == b'\n' || (byte == b'\r' && bytes.get(at + 1) != Some(&b'\n'));
            if ends_line {
                starts.push(at + 1);
            }
        }
        Self { starts }
    }

    /// Makes the index that of `text`, in which `edit` changed the text it
    /// was built from. It reads only the changed bytes.
    pub(crate) fn edit(&mut self, text: &str, edit: &Edit) {
        let bytes = text.as_bytes();
        // A start depends on the byte before it and on the byte at it.
        let first = edit.start.max(1);
        let from = self.starts.partition_point(|&start| start < first);
        let to = self.starts.partition_point(|&start| start <= edit.old_end);
        let to = to.max(from);
        for start in self.starts.iter_mut().skip(to) {
            *start = *start - edit.old_end + edit.new_end;
        }
        let new = (first..=edit.new_end).filter(|&at| {
            let before = bytes.get(at - 1);
            before == Some(&b'\n') || (before == Some(&b'\r') && bytes.get(at) != Some(&b'\n'))
        });
        self.starts.splice(from..to, new);
    }

    /// The start of a line and its text without the line end.
    fn line<'a>(&self, text: &'a str, line: usize) -> Option<(usize, &'a str)> {
        let start = *self.starts.get(line)?;
        let next = self.starts.get(line + 1).copied().unwrap_or(text.len());
        let whole = text.get(start..next).unwrap_or_default();
        let content = whole.strip_suffix('\n').unwrap_or(whole);
        Some((start, content.strip_suffix('\r').unwrap_or(content)))
    }

    /// The position of a document byte. A byte past the end gives the document
    /// end, one inside a character or a `\r\n` rounds down.
    pub(crate) fn position(&self, text: &str, byte: usize, encoding: Encoding) -> Position {
        let byte = byte.min(text.len());
        let line = self
            .starts
            .partition_point(|&start| start <= byte)
            .saturating_sub(1);
        let Some((start, content)) = self.line(text, line) else {
            return Position::default();
        };
        let character = encoding.character_at(content, byte.saturating_sub(start));
        Position {
            line: u32::try_from(line).unwrap_or(u32::MAX),
            character: u32::try_from(character).unwrap_or(u32::MAX),
        }
    }

    /// The document byte of a position, clamped to its line and rounded down
    /// to a character boundary. A line past the last gives the document end.
    pub(crate) fn offset(&self, text: &str, position: Position, encoding: Encoding) -> usize {
        let line = usize::try_from(position.line).unwrap_or(usize::MAX);
        let character = usize::try_from(position.character).unwrap_or(usize::MAX);
        self.line(text, line)
            .map_or(text.len(), |(start, content)| {
                start + encoding.byte_in(content, character)
            })
    }

    /// The positions of a range of document bytes. Tests compare with it;
    /// the handlers count positions along a line instead.
    #[cfg(test)]
    pub(crate) fn range(
        &self,
        text: &str,
        bytes: std::ops::Range<usize>,
        encoding: Encoding,
    ) -> crate::protocol::Range {
        crate::protocol::Range {
            start: self.position(text, bytes.start, encoding),
            end: self.position(text, bytes.end, encoding),
        }
    }
}

/// Applies one change of `didChange` to `text`. Positions are clamped as in
/// [`LineIndex::offset`]; a reversed range is read in order.
///
/// `index` is that of `text`, or `None` if it has not been built: a ranged
/// change builds it and keeps it in step, a whole text drops it.
pub(crate) fn apply_change(
    text: &mut String,
    index: &mut Option<LineIndex>,
    change: &ContentChange,
    encoding: Encoding,
) {
    let Some(range) = change.range else {
        text.clone_from(&change.text);
        *index = None;
        return;
    };
    let index = index.get_or_insert_with(|| LineIndex::new(text));
    let start = index.offset(text, range.start, encoding);
    let end = index.offset(text, range.end, encoding);
    let (start, old_end) = (start.min(end), start.max(end));
    text.replace_range(start..old_end, &change.text);
    let new_end = start + change.text.len();
    index.edit(
        text,
        &Edit {
            start,
            old_end,
            new_end,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::Encoding::{self, Utf8, Utf16, Utf32};
    use super::{LineIndex, apply_change};
    use crate::protocol::{ContentChange, Position, Range};

    const ENCODINGS: [Encoding; 3] = [Utf8, Utf16, Utf32];

    fn pos(line: u32, character: u32) -> Position {
        Position { line, character }
    }

    fn offset(text: &str, line: u32, character: u32, encoding: Encoding) -> usize {
        LineIndex::new(text).offset(text, pos(line, character), encoding)
    }

    fn position(text: &str, byte: usize, encoding: Encoding) -> Position {
        LineIndex::new(text).position(text, byte, encoding)
    }

    fn change(range: Option<(Position, Position)>, text: &str) -> ContentChange {
        ContentChange {
            range: range.map(|(start, end)| Range { start, end }),
            text: text.to_owned(),
        }
    }

    #[test]
    fn line_ends() {
        let cases: [(&str, &[usize]); 7] = [
            ("", &[0]),
            ("a\nb\n", &[0, 2, 4]),
            ("a\rb\r", &[0, 2, 4]),
            ("a\r\nb\r\n", &[0, 3, 6]),
            ("a\r\n\rb\n\r\nc", &[0, 3, 4, 6, 8]),
            ("\n\r", &[0, 1, 2]),
            ("\r\r\n\n", &[0, 1, 3, 4]),
        ];
        for (text, starts) in cases {
            assert_eq!(LineIndex::new(text).starts, starts, "{text:?}");
        }
    }

    #[test]
    fn crlf_and_lone_cr() {
        let text = "ab\r\ncd\ref";
        for encoding in ENCODINGS {
            assert_eq!(position(text, 2, encoding), pos(0, 2));
            // Between `\r` and `\n`: the line end.
            assert_eq!(position(text, 3, encoding), pos(0, 2));
            assert_eq!(position(text, 4, encoding), pos(1, 0));
            assert_eq!(position(text, 7, encoding), pos(2, 0));
            assert_eq!(offset(text, 0, 3, encoding), 2);
            assert_eq!(offset(text, 1, 9, encoding), 6);
            assert_eq!(offset(text, 2, 0, encoding), 7);
        }
    }

    #[test]
    fn line_and_character_past_the_end() {
        let text = "a\u{1d465}\nbc\n";
        for encoding in ENCODINGS {
            assert_eq!(offset(text, 0, u32::MAX, encoding), 5);
            assert_eq!(offset(text, 1, 99, encoding), 8);
            assert_eq!(offset(text, 2, 0, encoding), text.len());
            assert_eq!(offset(text, 2, 7, encoding), text.len());
            assert_eq!(offset(text, 3, 0, encoding), text.len());
            assert_eq!(offset(text, u32::MAX, u32::MAX, encoding), text.len());
            assert_eq!(position(text, usize::MAX, encoding), pos(2, 0));
            assert_eq!(offset("", 0, 3, encoding), 0);
            assert_eq!(position("", 3, encoding), pos(0, 0));
        }
    }

    #[test]
    fn astral_characters() {
        // 1, 4, 1 bytes; 1, 2, 1 UTF-16 units; one `char` each.
        let text = "x\ny\u{1d465}z";
        for (encoding, after) in [(Utf8, 5), (Utf16, 3), (Utf32, 2)] {
            assert_eq!(position(text, 7, encoding), pos(1, after), "{encoding:?}");
            assert_eq!(offset(text, 1, after, encoding), 7, "{encoding:?}");
        }
    }

    #[test]
    fn inside_a_character_rounds_down() {
        let text = "a\u{1d465}\u{e9}";
        // Between the surrogates.
        assert_eq!(offset(text, 0, 2, Utf16), 1);
        // Inside the UTF-8 sequences.
        for character in 2..5 {
            assert_eq!(offset(text, 0, character, Utf8), 1);
        }
        assert_eq!(offset(text, 0, 6, Utf8), 5);
        assert_eq!(position(text, 3, Utf8), pos(0, 1));
        assert_eq!(position(text, 3, Utf16), pos(0, 1));
        assert_eq!(position(text, 6, Utf32), pos(0, 2));
    }

    #[test]
    fn a_range_is_two_positions() {
        let text = "a\n\u{1d465}b";
        let range = LineIndex::new(text).range(text, 0..6, Utf16);
        assert_eq!((range.start, range.end), (pos(0, 0), pos(1, 2)));
    }

    #[test]
    fn changes() {
        let mut index = None;
        let mut text = String::from("one\r\ntwo\rthree");
        apply_change(
            &mut text,
            &mut index,
            &change(Some((pos(0, 3), pos(1, 0))), " "),
            Utf16,
        );
        assert_eq!(text, "one two\rthree");
        // Past the end appends.
        apply_change(
            &mut text,
            &mut index,
            &change(Some((pos(9, 0), pos(9, 9))), "!"),
            Utf16,
        );
        assert_eq!(text, "one two\rthree!");
        // A reversed range.
        apply_change(
            &mut text,
            &mut index,
            &change(Some((pos(0, 3), pos(0, 0))), "1"),
            Utf16,
        );
        assert_eq!(text, "1 two\rthree!");
        apply_change(&mut text, &mut index, &change(None, "new"), Utf16);
        assert_eq!(text, "new");
    }

    #[test]
    fn changes_at_positions_that_name_no_boundary() {
        // A character past the line end stops before the line end.
        let mut index = None;
        let mut text = String::from("ab\r\ncd");
        apply_change(
            &mut text,
            &mut index,
            &change(Some((pos(0, 9), pos(0, 9))), "!"),
            Utf16,
        );
        assert_eq!(text, "ab!\r\ncd");
        // Between the surrogates, and inside a UTF-8 sequence.
        for (encoding, inside) in [(Utf16, 2), (Utf8, 3)] {
            let mut index = None;
            let mut text = String::from("a\u{1d465}b");
            let at = pos(0, inside);
            apply_change(
                &mut text,
                &mut index,
                &change(Some((at, at)), "!"),
                encoding,
            );
            assert_eq!(text, "a!\u{1d465}b", "{encoding:?}");
        }
    }

    /// Xorshift, as the core's fuzz tests use.
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, bound: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 % u64::try_from(bound).unwrap()).unwrap()
        }

        fn text(&mut self, longest: usize) -> String {
            const ALPHABET: [&str; 9] = [
                "a",
                " ",
                "$",
                "\u{e9}",
                "\u{4e2d}",
                "\u{1d465}",
                "\r",
                "\n",
                "\r\n",
            ];
            (0..self.below(longest + 1))
                .map(|_| ALPHABET[self.below(ALPHABET.len())])
                .collect()
        }
    }

    /// Every byte a position can name: a character boundary that is not
    /// between `\r` and `\n`.
    fn boundaries(text: &str) -> Vec<usize> {
        text.char_indices()
            .map(|(byte, _)| byte)
            .chain([text.len()])
            .filter(|&byte| !(text[..byte].ends_with('\r') && text[byte..].starts_with('\n')))
            .collect()
    }

    /// The position of a boundary, counted from the start of the text.
    fn reference(text: &str, byte: usize, encoding: Encoding) -> Position {
        let (mut line, mut character) = (0, 0);
        let mut chars = text[..byte].chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\n' || (c == '\r' && chars.peek() != Some(&'\n')) {
                line += 1;
                character = 0;
            } else if c != '\r' {
                character += match encoding {
                    Utf8 => c.len_utf8(),
                    Utf16 => c.len_utf16(),
                    Utf32 => 1,
                };
            }
        }
        pos(line, u32::try_from(character).unwrap())
    }

    #[test]
    fn round_trips_over_every_boundary() {
        let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
        for _ in 0..2000 {
            let text = rng.text(24);
            let index = LineIndex::new(&text);
            for encoding in ENCODINGS {
                for byte in boundaries(&text) {
                    let found = index.position(&text, byte, encoding);
                    assert_eq!(found, reference(&text, byte, encoding), "{text:?} {byte}");
                    assert_eq!(index.offset(&text, found, encoding), byte, "{text:?}");
                }
                // Any position, valid or not, gives a boundary.
                for _ in 0..8 {
                    let at = pos(
                        u32::try_from(rng.below(8)).unwrap(),
                        u32::try_from(rng.below(40)).unwrap(),
                    );
                    let byte = index.offset(&text, at, encoding);
                    assert!(boundaries(&text).contains(&byte), "{text:?} {at:?}");
                }
            }
        }
    }

    #[test]
    fn the_applier_matches_a_string_edit() {
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        for encoding in ENCODINGS {
            let mut text = rng.text(24);
            let mut index = None;
            for _ in 0..2000 {
                if text.len() > 200 {
                    text = rng.text(24);
                    index = None;
                }
                let at = boundaries(&text);
                let (a, b) = (at[rng.below(at.len())], at[rng.below(at.len())]);
                let (start, end) = (a.min(b), a.max(b));
                let new = rng.text(6);
                let range = (
                    reference(&text, start, encoding),
                    reference(&text, end, encoding),
                );
                let mut expected = text.clone();
                expected.replace_range(start..end, &new);
                apply_change(&mut text, &mut index, &change(Some(range), &new), encoding);
                assert_eq!(text, expected);
                assert_eq!(index, Some(LineIndex::new(&text)), "{text:?}");
            }
        }
    }
}
