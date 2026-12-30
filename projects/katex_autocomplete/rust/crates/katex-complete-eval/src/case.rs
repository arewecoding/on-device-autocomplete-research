//! The rows of the evaluation set, and what the other subcommands share with
//! the cutter: reading formulas, token keys, split units and SHA-256
//! (`docs/rust-release-design.md`, sections 4.2 and 4.3).

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;
use std::io::BufRead;

use katex_complete::{Token, TokenKind, next_token};
use serde::{Deserialize, Serialize};

/// One formula, a row of `formulas.jsonl`. Unknown fields are ignored.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Formula {
    /// Unique in its file. Rows read without one are numbered.
    #[serde(default)]
    pub id: String,
    /// The formula.
    pub source: String,
    /// Display mode.
    #[serde(default)]
    pub display: bool,
    /// The stratum.
    #[serde(default)]
    pub origin: String,
    /// The source object, before near-duplicates are joined. Absent means the
    /// formula itself. [`assign_units`] replaces it by the final unit.
    #[serde(default)]
    pub unit: String,
    /// `dev` or `test`, set by [`assign_units`]; a value in the file is
    /// recomputed, never trusted.
    #[serde(default)]
    pub split: String,
}

/// What a producer sees: a row of `inputs.jsonl` or `sim-inputs.jsonl`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Input {
    /// Opaque.
    pub id: String,
    /// The formula up to the cursor.
    pub prefix: String,
    /// Display mode.
    pub display: bool,
    /// `automatic` or `invoked`.
    pub trigger: String,
}

/// The class of a prefix case (section 4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Class {
    /// Just after `\`.
    P0,
    /// After one letter of an unfinished command word.
    P1,
    /// After two letters.
    P2,
    /// After three letters.
    P3,
    /// Inside `\begin{` with no letter.
    Env0,
    /// Inside `\begin{` after one letter.
    Env1,
    /// Inside `\begin{` after two letters.
    Env2,
    /// After `\end{`.
    End,
    /// Before a closer.
    Close,
    /// Inside an open group where no closer comes next.
    NoClose,
    /// Right after `^` or `_`.
    Script,
    /// Where a delimiter comes next.
    Delim,
    /// A boundary where a command comes next.
    Cmd,
    /// A boundary where an ordinary character comes next.
    Char,
}

impl Class {
    /// Every class.
    pub const ALL: [Self; 14] = [
        Self::P0,
        Self::P1,
        Self::P2,
        Self::P3,
        Self::Env0,
        Self::Env1,
        Self::Env2,
        Self::End,
        Self::Close,
        Self::NoClose,
        Self::Script,
        Self::Delim,
        Self::Cmd,
        Self::Char,
    ];

    /// The name in the files.
    pub fn name(self) -> &'static str {
        match self {
            Self::P0 => "P0",
            Self::P1 => "P1",
            Self::P2 => "P2",
            Self::P3 => "P3",
            Self::Env0 => "ENV0",
            Self::Env1 => "ENV1",
            Self::Env2 => "ENV2",
            Self::End => "END",
            Self::Close => "CLOSE",
            Self::NoClose => "NOCLOSE",
            Self::Script => "SCRIPT",
            Self::Delim => "DELIM",
            Self::Cmd => "CMD",
            Self::Char => "CHAR",
        }
    }

    /// The quota of set v1. The 50 of ENV0-2 is shared among the three, which
    /// makes the total of the design, 730.
    pub fn quota(self) -> usize {
        match self {
            Self::P0 | Self::Script => 40,
            Self::P1 | Self::P2 | Self::Cmd | Self::Char => 80,
            Self::P3 | Self::NoClose => 60,
            Self::Env0 | Self::Env1 => 17,
            Self::Env2 => 16,
            Self::End | Self::Delim => 30,
            Self::Close => 100,
        }
    }
}

/// The answer of a case, a row of `gold.jsonl`. Positions are UTF-8 bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_field_names)] // `goldFrom` is the name in the files.
pub struct Gold {
    /// The id of its input.
    pub id: String,
    /// The formula's id.
    pub formula: String,
    /// The class.
    pub class: Class,
    /// Where the formula is cut.
    pub cursor: usize,
    /// The gold text that a hit must reach the end of.
    pub target: String,
    /// Where the target starts in the formula.
    pub gold_from: usize,
    /// Open groups, `\left` pairs and environments at the cursor.
    pub depth: usize,
    /// Inside a `^` or `_` argument.
    pub in_script: bool,
}

/// Reads formulas, one JSON object per line. An error names a line and never
/// quotes it: the lines may be private.
pub fn read_formulas(reader: impl BufRead) -> Result<Vec<Formula>, String> {
    let mut formulas = Vec::new();
    let mut ids = HashSet::new();
    for (index, line) in reader.lines().enumerate() {
        let row = index + 1;
        let line = line.map_err(|_| format!("line {row}: cannot be read as UTF-8"))?;
        if line.trim().is_empty() {
            continue;
        }
        let mut formula: Formula =
            serde_json::from_str(&line).map_err(|_| format!("line {row}: not a formula row"))?;
        if formula.id.is_empty() {
            formula.id = format!("formula-{row:06}");
        }
        if !ids.insert(formula.id.clone()) {
            return Err(format!("line {row}: the id is taken"));
        }
        formulas.push(formula);
    }
    Ok(formulas)
}

/// The tokens of a formula, spaces and comments left out.
pub fn tokens(source: &str) -> Vec<Token<'_>> {
    let mut result = Vec::new();
    let mut at = 0;
    while let Some(token) = next_token(source, at, false) {
        at = token.span.end as usize;
        if !matches!(token.kind, TokenKind::Space | TokenKind::Comment { .. }) {
            result.push(token);
        }
    }
    result
}

/// The whitespace-free token key. Tokens are separated, so that `\a b` and
/// `\ab` differ.
pub fn token_key(source: &str) -> String {
    let texts: Vec<&str> = tokens(source).iter().map(|token| token.text).collect();
    texts.join("\u{1f}")
}

/// The token key with every letter replaced by `a` and every number by `0`.
pub fn near_key(source: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let mut in_number = false;
    for token in tokens(source) {
        let first = token.text.chars().next();
        let char_token = token.kind == TokenKind::Char;
        let digit = char_token && first.is_some_and(char::is_numeric);
        if digit {
            // The digits of one number are one `0`.
            if !in_number {
                parts.push("0");
            }
        } else if char_token && first.is_some_and(char::is_alphabetic) {
            parts.push("a");
        } else {
            parts.push(token.text);
        }
        in_number = digit;
    }
    parts.join("\u{1f}")
}

/// Sets each formula's final `unit` and its `split`. Units that hold
/// near-duplicate formulas are joined whole, so that neither a source object
/// nor a near-duplicate crosses the split; the joined unit takes the name of
/// the unit of its first formula in id order. Running it again changes nothing.
pub fn assign_units(formulas: &mut [Formula]) {
    let mut order: Vec<usize> = (0..formulas.len()).collect();
    order.sort_by(|&a, &b| formulas[a].id.cmp(&formulas[b].id));
    for formula in formulas.iter_mut() {
        if formula.unit.is_empty() {
            formula.unit = format!("{}:{}", formula.origin, formula.id);
        }
    }
    // Union-find over the places in `order`: a root is its set's first.
    let mut parent: Vec<usize> = (0..order.len()).collect();
    let mut units: BTreeMap<&str, usize> = BTreeMap::new();
    let mut near: BTreeMap<String, usize> = BTreeMap::new();
    for (place, &index) in order.iter().enumerate() {
        let formula = &formulas[index];
        let same_unit = *units.entry(&formula.unit).or_insert(place);
        join(&mut parent, same_unit, place);
        let same_near = *near.entry(near_key(&formula.source)).or_insert(place);
        join(&mut parent, same_near, place);
    }
    let names: Vec<String> = (0..order.len())
        .map(|place| formulas[order[root(&mut parent, place)]].unit.clone())
        .collect();
    for (&index, unit) in order.iter().zip(names) {
        split_of(&unit).clone_into(&mut formulas[index].split);
        formulas[index].unit = unit;
    }
}

/// How many units hold each number of formulas. Near-duplicates join units in
/// chains, so this shows whether one unit has swallowed the set.
pub fn unit_sizes(formulas: &[Formula]) -> BTreeMap<usize, usize> {
    let mut members: BTreeMap<&str, usize> = BTreeMap::new();
    for formula in formulas {
        *members.entry(&formula.unit).or_default() += 1;
    }
    let mut sizes = BTreeMap::new();
    for size in members.into_values() {
        *sizes.entry(size).or_default() += 1;
    }
    sizes
}

fn root(parent: &mut [usize], mut at: usize) -> usize {
    while parent[at] != at {
        parent[at] = parent[parent[at]];
        at = parent[at];
    }
    at
}

fn join(parent: &mut [usize], a: usize, b: usize) {
    let (a, b) = (root(parent, a), root(parent, b));
    parent[a.max(b)] = a.min(b);
}

/// `dev` if the digest of the unit, read as one big-endian number, is below 4
/// modulo 10.
pub fn split_of(unit: &str) -> &'static str {
    let rest = sha256(unit.as_bytes())
        .iter()
        .fold(0_u32, |rest, &byte| (rest * 256 + u32::from(byte)) % 10);
    if rest < 4 { "dev" } else { "test" }
}

/// The round constants of SHA-256.
const K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// SHA-256 (FIPS 180-4), here because the lockfile has no crate for it.
#[allow(clippy::many_single_char_names)] // The names of the standard.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];
    // A one bit, zeros up to 56 modulo 64, then the length in bits.
    let mut message = data.to_vec();
    message.push(0x80);
    message.resize((data.len() + 9).next_multiple_of(64) - 8, 0);
    message.extend_from_slice(&(data.len() as u64 * 8).to_be_bytes());
    for block in message.chunks_exact(64) {
        let mut w = [0_u32; 64];
        for (word, bytes) in w.iter_mut().zip(block.chunks_exact(4)) {
            *word = bytes.iter().fold(0, |all, &b| (all << 8) | u32::from(b));
        }
        for t in 16..64 {
            let s0 = w[t - 15].rotate_right(7) ^ w[t - 15].rotate_right(18) ^ (w[t - 15] >> 3);
            let s1 = w[t - 2].rotate_right(17) ^ w[t - 2].rotate_right(19) ^ (w[t - 2] >> 10);
            w[t] = w[t - 16]
                .wrapping_add(s0)
                .wrapping_add(w[t - 7])
                .wrapping_add(s1);
        }
        let mut v = state;
        for (&k, &word) in K.iter().zip(&w) {
            let [a, b, c, d, e, f, g, h] = v;
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choice = (e & f) ^ (!e & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(choice)
                .wrapping_add(k)
                .wrapping_add(word);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let majority = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(majority);
            v = [t1.wrapping_add(t2), a, b, c, d.wrapping_add(t1), e, f, g];
        }
        for (word, add) in state.iter_mut().zip(v) {
            *word = word.wrapping_add(add);
        }
    }
    let mut digest = [0; 32];
    for (bytes, word) in digest.chunks_exact_mut(4).zip(state) {
        bytes.copy_from_slice(&word.to_be_bytes());
    }
    digest
}

/// The digest in lowercase hexadecimal.
pub fn hex(digest: [u8; 32]) -> String {
    digest.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

#[cfg(test)]
mod tests {
    use super::{
        Formula, assign_units, hex, near_key, read_formulas, sha256, token_key, unit_sizes,
    };

    fn formula(id: &str, source: &str, unit: &str) -> Formula {
        Formula {
            id: id.to_owned(),
            source: source.to_owned(),
            origin: "o".to_owned(),
            unit: unit.to_owned(),
            ..Formula::default()
        }
    }

    #[test]
    fn sha256_matches_the_standard_vectors() {
        let vectors: [(&str, &str); 3] = [
            (
                "",
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                "abc",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (
                // Two blocks.
                "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
        ];
        for (text, digest) in vectors {
            assert_eq!(hex(sha256(text.as_bytes())), digest, "{text:?}");
        }
    }

    #[test]
    fn keys_ignore_space_and_near_keys_ignore_names_of_letters_and_numbers() {
        assert_eq!(token_key("\\frac{ a }{b} % c"), token_key("\\frac{a}{b}"));
        assert_ne!(token_key("\\a b"), token_key("\\ab"));
        assert_eq!(near_key("x_{12} + \\alpha"), near_key("y_{7}+\\alpha"));
        assert_ne!(near_key("x + \\alpha"), near_key("x + \\beta"));
        assert_ne!(near_key("x^2"), near_key("x^{2}"));
    }

    #[test]
    fn near_duplicates_and_source_objects_never_cross_the_split() {
        let mut formulas = vec![
            // c and a are near-duplicates; b shares c's source object.
            formula("c", "y^{3} + \\pi", "second"),
            formula("b", "\\sqrt{2}", "second"),
            formula("a", "x^{2} + \\pi", "first"),
            formula("d", "\\frac{1}{2}", ""),
        ];
        assign_units(&mut formulas);
        let units: Vec<&str> = formulas.iter().map(|f| f.unit.as_str()).collect();
        assert_eq!(units, ["first", "first", "first", "o:d"]);
        assert_eq!(formulas[0].split, formulas[2].split);
        assert_eq!(
            unit_sizes(&formulas).into_iter().collect::<Vec<_>>(),
            [(1, 1), (3, 1)]
        );
        let before: Vec<String> = formulas.iter().map(|f| f.split.clone()).collect();
        assign_units(&mut formulas);
        let after: Vec<String> = formulas.iter().map(|f| f.split.clone()).collect();
        assert_eq!(before, after);
    }

    #[test]
    fn rows_are_numbered_and_errors_quote_nothing() {
        let rows = "{\"source\":\"x\"}\n\n{\"source\":\"y\",\"display\":true}\r\n";
        let read = read_formulas(rows.as_bytes()).unwrap();
        assert_eq!(
            (read[0].id.as_str(), read[0].display),
            ("formula-000001", false)
        );
        assert_eq!(
            (read[1].id.as_str(), read[1].display),
            ("formula-000003", true)
        );
        let error = read_formulas("{\"source\":\"x\",\"display\":\"CANARY\"}".as_bytes());
        assert_eq!(error.unwrap_err(), "line 1: not a formula row");
        let twice = "{\"id\":\"a\",\"source\":\"x\"}\n{\"id\":\"a\",\"source\":\"y\"}";
        assert_eq!(
            read_formulas(twice.as_bytes()).unwrap_err(),
            "line 2: the id is taken"
        );
    }
}
