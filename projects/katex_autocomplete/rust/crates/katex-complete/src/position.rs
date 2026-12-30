//! Conversion between UTF-8 byte offsets and the caller's position encoding.

/// How positions in requests and responses are counted.
///
/// The core works in UTF-8 bytes. Browsers, CodeMirror and the Language
/// Server Protocol count UTF-16 code units, so their adapters use `Utf16`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
#[non_exhaustive]
pub enum PositionEncoding {
    /// Byte offsets into the UTF-8 source.
    #[default]
    Utf8,
    /// UTF-16 code unit offsets.
    Utf16,
}

impl PositionEncoding {
    /// Converts an offset in this encoding to a byte offset into `source`.
    ///
    /// Offsets past the end are clamped to the end, and an offset inside a
    /// scalar value is rounded down to its start, so the result is always a
    /// character boundary.
    #[must_use]
    pub fn to_byte(self, source: &str, offset: usize) -> usize {
        match self {
            Self::Utf8 => floor_boundary(source, offset),
            Self::Utf16 => {
                let mut units = 0;
                for (byte, c) in source.char_indices() {
                    units += c.len_utf16();
                    if units > offset {
                        return byte;
                    }
                }
                source.len()
            }
        }
    }

    /// Converts a byte offset into `source` to an offset in this encoding.
    ///
    /// Bytes past the end are clamped to the end, and a byte inside a scalar
    /// value is rounded down to its start.
    #[must_use]
    pub fn from_byte(self, source: &str, byte: usize) -> usize {
        let byte = floor_boundary(source, byte);
        match self {
            Self::Utf8 => byte,
            Self::Utf16 => source[..byte].chars().map(char::len_utf16).sum(),
        }
    }
}

/// The last character boundary at or before `byte`, clamped to the length.
fn floor_boundary(source: &str, byte: usize) -> usize {
    let mut byte = byte.min(source.len());
    while !source.is_char_boundary(byte) {
        byte -= 1;
    }
    byte
}

#[cfg(test)]
mod tests {
    use super::PositionEncoding::{Utf8, Utf16};

    // a (1 byte, 1 unit), é (2, 1), 中 (3, 1), 𝑥 (4, 2), b (1, 1)
    const SOURCE: &str = "a\u{e9}\u{4e2d}\u{1d465}b";

    #[test]
    fn utf16_round_trips_on_every_boundary() {
        let bytes: Vec<usize> = SOURCE
            .char_indices()
            .map(|(i, _)| i)
            .chain([SOURCE.len()])
            .collect();
        let units: Vec<usize> = bytes.iter().map(|&b| Utf16.from_byte(SOURCE, b)).collect();
        assert_eq!(bytes, [0, 1, 3, 6, 10, 11]);
        assert_eq!(units, [0, 1, 2, 3, 5, 6]);
        for (&byte, &unit) in bytes.iter().zip(&units) {
            assert_eq!(Utf16.to_byte(SOURCE, unit), byte);
            assert_eq!(Utf8.to_byte(SOURCE, byte), byte);
            assert_eq!(Utf8.from_byte(SOURCE, byte), byte);
        }
    }

    #[test]
    fn offsets_inside_a_scalar_round_down() {
        // Between the two surrogates of U+1D465.
        assert_eq!(Utf16.to_byte(SOURCE, 4), 6);
        assert_eq!(Utf8.to_byte(SOURCE, 8), 6);
        assert_eq!(Utf8.from_byte(SOURCE, 2), 1);
        assert_eq!(Utf16.from_byte(SOURCE, 9), 3);
    }

    #[test]
    fn offsets_past_the_end_are_clamped() {
        for encoding in [Utf8, Utf16] {
            assert_eq!(encoding.to_byte(SOURCE, usize::MAX), SOURCE.len());
            assert_eq!(encoding.to_byte("", 3), 0);
            assert_eq!(encoding.from_byte("", 3), 0);
        }
        assert_eq!(Utf16.from_byte(SOURCE, usize::MAX), 6);
    }
}
