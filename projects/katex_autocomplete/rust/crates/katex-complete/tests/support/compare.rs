//! The comparison of `check` with what `KaTeX` did, and the tallies of the
//! report (`docs/rust-checker-design.md`, sections 3.3 and 4.4).
//!
//! `tests/differential.rs` and `examples/check.rs` both include this file,
//! beside `support/json.rs` as the module `json` of their crate root. Nothing
//! here puts the text of a row into a message: the example also reads note
//! formulas.

// Each of the two crates uses a part of it.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::sync::Arc;

use katex_complete::grammar::{Diagnostic, ErrorKind, Grammar, Strictness};
use katex_complete::{MathMode, PositionEncoding};

use crate::json::{field, json_string};

/// The most E1, and the most E3, rows in percent of the positioned invalid rows
/// of one setting.
pub const EXCEPTION_CAP_PERCENT: f64 = 1.0;

/// The reasons an `allow.jsonl` entry may give: id and sentence. All refer to
/// "Known differences" in section 13 of `docs/rust-grammar-design.md`.
pub const REASONS: [(&str, &str); 11] = [
    (
        "expansion-lookahead",
        "A catalog macro depends on what its expansion looks ahead at (design section 13).",
    ),
    (
        "expand-tricks",
        "`\\noexpand` and `\\expandafter` tricks are not followed (design section 13).",
    ),
    (
        "text-or-math",
        "`\\TextOrMath` is not followed (design section 13).",
    ),
    (
        "size-lookahead",
        "An unbraced size then a scanned argument is refused (design section 13).",
    ),
    (
        "size-contents",
        "Trailing content or a command inside a braced size is refused (design section 13).",
    ),
    (
        "definition-place",
        "Definitions are not read in this place (design section 13).",
    ),
    (
        "redefined-character",
        "Some commands are refused once a character has a meaning (design section 13).",
    ),
    (
        "cd",
        "Some forms inside `CD` are refused (design section 13).",
    ),
    (
        "tag-font",
        "`\\tag` is set in a font the grammar does not follow (design section 13).",
    ),
    (
        "tmspace",
        "`\\tmspace` splices its sizes unbraced (design section 13).",
    ),
    (
        "other",
        "Another difference of design section 13; the entry needs a `note`.",
    ),
];

/// The mutation kinds of `rust/oracle/mutate.mjs`. Another string is shown as
/// `other`, so that input text cannot reach the report.
const MUTATION_KINDS: [&str; 16] = [
    "amp-newline",
    "delete",
    "delete-close-brace",
    "delete-open-brace",
    "double-script",
    "duplicate",
    "env-name",
    "flip-mode",
    "hline",
    "insert",
    "left-right",
    "misspell",
    "replace",
    "stray-close-brace",
    "swap",
    "truncate",
];

/// The `strict` setting of a row's record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Setting {
    Warn,
    Error,
}

impl Setting {
    pub const ALL: [Setting; 2] = [Setting::Warn, Setting::Error];

    pub fn name(self) -> &'static str {
        match self {
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }

    pub fn strictness(self) -> Strictness {
        match self {
            Self::Warn => Strictness::Default,
            Self::Error => Strictness::Error,
        }
    }
}

/// Where `KaTeX`'s position points.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PositionKind {
    Token,
    Eof,
    Foreign,
    None,
    Crash,
}

/// A refusal of `KaTeX`.
#[derive(Clone, Debug)]
pub struct Refusal {
    pub kind: PositionKind,
    /// UTF-16; set for `Token` and `Eof`.
    pub position: Option<u32>,
    pub class: String,
    pub scan: Option<u32>,
    pub def_end: Option<u32>,
}

/// What `KaTeX` did with a source under one setting.
#[derive(Clone, Debug)]
pub enum Record {
    Ok,
    Refused(Refusal),
}

impl fmt::Display for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self::Refused(r) = self else {
            return f.write_str("ok");
        };
        write!(f, "{:?}", r.kind)?;
        if let Some(position) = r.position {
            write!(f, " {position}")?;
        }
        write!(f, " {}", r.class)?;
        if let Some(scan) = r.scan {
            write!(f, " scan={scan}")?;
        }
        if let Some(end) = r.def_end {
            write!(f, " def_end={end}")?;
        }
        Ok(())
    }
}

/// One line of a stratum file.
#[derive(Clone, Debug)]
pub struct Row {
    pub source: String,
    pub display: bool,
    /// The mutation, in the mutant strata.
    pub kind: Option<&'static str>,
    /// The record of each setting the row has, by [`Setting`].
    records: [Option<Record>; 2],
}

impl Row {
    pub fn record(&self, setting: Setting) -> Option<&Record> {
        self.records[setting as usize].as_ref()
    }
}

/// `{"name": n}` in the fifth element of a record.
fn extra(rest: &str, name: &str) -> Option<u32> {
    let digits = field(rest, name)?;
    let end = digits.find(|c: char| !c.is_ascii_digit())?;
    digits[..end].parse().ok()
}

fn parse_record(text: &str) -> Option<Record> {
    let text = text.strip_prefix('[')?;
    // Neither a number nor a class id holds a `]`.
    let text = &text[..text.find(']')?];
    let mut parts = text.splitn(5, ',');
    let kind = match json_string(parts.next()?.trim())?.as_str() {
        "ok" => return Some(Record::Ok),
        "token" => PositionKind::Token,
        "eof" => PositionKind::Eof,
        "foreign" => PositionKind::Foreign,
        "none" => PositionKind::None,
        "crash" => PositionKind::Crash,
        _ => return None,
    };
    let position = match parts.next()?.trim() {
        "null" => None,
        number => Some(number.parse().ok()?),
    };
    if position.is_some() != matches!(kind, PositionKind::Token | PositionKind::Eof) {
        return None;
    }
    let _length = parts.next()?;
    let mut class = json_string(parts.next()?.trim())?;
    if !class
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        "invalid-class-id".clone_into(&mut class);
    }
    // The closing `]` is cut off, so the object keeps its own `}`.
    let rest = parts.next().unwrap_or_default();
    Some(Record::Refused(Refusal {
        kind,
        position,
        class,
        scan: extra(rest, "scan"),
        def_end: extra(rest, "def_end"),
    }))
}

fn parse_bool(text: &str) -> Option<bool> {
    if text.starts_with("true") {
        Some(true)
    } else if text.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

/// Reads one row. `None` if it is not one.
pub fn parse_row(line: &str) -> Option<Row> {
    let line = line.trim();
    if !line.starts_with('{') || !line.ends_with('}') {
        return None;
    }
    let source = json_string(field(line, "source")?)?;
    let display = parse_bool(field(line, "display")?)?;
    let kind = match field(line, "kind") {
        Some(text) => {
            let name = json_string(text)?;
            Some(
                MUTATION_KINDS
                    .into_iter()
                    .find(|&k| k == name)
                    .unwrap_or("other"),
            )
        }
        None => None,
    };
    let record = |name| match field(line, name) {
        Some(text) => parse_record(text).map(Some),
        None => Some(None),
    };
    let (warn, error) = (record("warn")?, record("error")?);
    let records = match field(line, "strict") {
        None => {
            let error = error.or_else(|| warn.clone());
            [Some(warn?), error]
        }
        Some(text) => match json_string(text)?.as_str() {
            "default" if error.is_none() => [Some(warn?), None],
            "error" if warn.is_none() => [None, Some(error?)],
            _ => return None,
        },
    };
    Some(Row {
        source,
        display,
        kind,
        records,
    })
}

/// The grammars of both modes and settings, without host macros.
pub struct Checker {
    grammars: [[Arc<Grammar>; 2]; 2],
}

impl Checker {
    pub fn new() -> Self {
        let grammars = [MathMode::Inline, MathMode::Display].map(|mode| {
            Setting::ALL.map(|setting| {
                Grammar::new(mode, setting.strictness(), &[]).expect("no host macros")
            })
        });
        Self { grammars }
    }

    /// The diagnostics of `check`, in UTF-16.
    pub fn check(&self, row: &Row, setting: Setting) -> Vec<Diagnostic> {
        self.grammars[usize::from(row.display)][setting as usize]
            .check(&row.source, PositionEncoding::Utf16)
            .diagnostics
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Validity {
    Agree,
    OverStrict,
    OverLenient,
}

/// How an end-class row with `scan` agreed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanHit {
    EndDiagnostic,
    Inside,
}

/// The span measure a row belongs to, and whether it agrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanClass {
    /// `KaTeX` renders the source.
    Valid,
    /// Validity only.
    NoPosition,
    Foreign,
    Crash,
    Token(bool),
    EndPlain(bool),
    EndScan(Option<ScanHit>),
    E1,
    E3,
}

#[derive(Clone, Copy, Debug)]
pub struct Verdict {
    pub validity: Validity,
    pub span: SpanClass,
}

fn is_end(diagnostic: &Diagnostic, len: u32) -> bool {
    matches!(
        diagnostic.kind,
        ErrorKind::Unclosed | ErrorKind::MissingArgument
    ) && diagnostic.span.start == len
        && diagnostic.span.end == len
}

/// The exception that covers a row whose span does not agree.
fn exception(refusal: &Refusal, first: Option<&Diagnostic>) -> Option<SpanClass> {
    let (r, position) = (first?, refusal.position?);
    if r.kind == ErrorKind::MiddleWithoutLeft && r.span.start < position {
        return Some(SpanClass::E1);
    }
    // `position` is inside that body by the definition of `def_end`.
    refusal
        .def_end
        .is_some_and(|end| r.span.start > end)
        .then_some(SpanClass::E3)
}

/// The rule of section 3.3. `len` is the source length and `diagnostics` are
/// those of `check`, both in UTF-16.
pub fn compare(record: &Record, diagnostics: &[Diagnostic], len: u32) -> Verdict {
    let first = diagnostics.first();
    let Record::Refused(refusal) = record else {
        let validity = if first.is_none() {
            Validity::Agree
        } else {
            Validity::OverStrict
        };
        return Verdict {
            validity,
            span: SpanClass::Valid,
        };
    };
    let validity = if first.is_some() {
        Validity::Agree
    } else {
        Validity::OverLenient
    };
    let (span, hit) = match refusal.kind {
        PositionKind::None => (SpanClass::NoPosition, true),
        PositionKind::Foreign => (SpanClass::Foreign, true),
        PositionKind::Crash => (SpanClass::Crash, true),
        PositionKind::Token => {
            let hit = first.is_some_and(|r| Some(r.span.start) == refusal.position);
            (SpanClass::Token(hit), hit)
        }
        PositionKind::Eof => {
            let end = first.is_some_and(|r| is_end(r, len));
            match refusal.scan {
                None => (SpanClass::EndPlain(end), end),
                Some(scan) => {
                    let inside = first.is_some_and(|r| r.span.start > scan)
                        && diagnostics.iter().any(|d| {
                            is_end(d, len)
                                && d.kind == ErrorKind::Unclosed
                                && d.opener.is_some_and(|o| o.start == scan)
                        });
                    let how = if end {
                        Some(ScanHit::EndDiagnostic)
                    } else {
                        inside.then_some(ScanHit::Inside)
                    };
                    (SpanClass::EndScan(how), how.is_some())
                }
            }
        }
    };
    let span = if hit {
        span
    } else {
        exception(refusal, first).unwrap_or(span)
    };
    Verdict { validity, span }
}

/// Compares one row under one setting. `None` if the row does not have it.
pub fn judge(checker: &Checker, row: &Row, setting: Setting) -> Option<(Verdict, Vec<Diagnostic>)> {
    let record = row.record(setting)?;
    let diagnostics = checker.check(row, setting);
    let len = u32::try_from(row.source.encode_utf16().count()).unwrap_or(u32::MAX);
    let verdict = compare(record, &diagnostics, len);
    Some((verdict, diagnostics))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ValidityCount {
    pub rows: u64,
    pub agree: u64,
    pub over_strict: u64,
    pub over_lenient: u64,
}

impl ValidityCount {
    fn add(&mut self, validity: Validity) {
        self.rows += 1;
        match validity {
            Validity::Agree => self.agree += 1,
            Validity::OverStrict => self.over_strict += 1,
            Validity::OverLenient => self.over_lenient += 1,
        }
    }

    fn merge(&mut self, other: Self) {
        self.rows += other.rows;
        self.agree += other.agree;
        self.over_strict += other.over_strict;
        self.over_lenient += other.over_lenient;
    }

    pub fn percent(self) -> f64 {
        percent(self.agree, self.rows)
    }
}

/// `part` of `whole` in percent; all of nothing.
#[allow(clippy::cast_precision_loss)] // Row counts are small.
pub fn percent(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        100.0
    } else {
        100.0 * part as f64 / whole as f64
    }
}

/// Rows of one span measure that agree, of all of them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hits {
    pub hit: u64,
    pub rows: u64,
}

impl Hits {
    fn add(&mut self, hit: bool) {
        self.rows += 1;
        self.hit += u64::from(hit);
    }

    pub fn merge(&mut self, other: Self) {
        self.hit += other.hit;
        self.rows += other.rows;
    }

    pub fn percent(self) -> f64 {
        percent(self.hit, self.rows)
    }
}

impl fmt::Display for Hits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = if self.rows == 0 {
            "-".to_owned()
        } else {
            format!("{}/{} {:.2}%", self.hit, self.rows, self.percent())
        };
        f.pad(&text)
    }
}

/// The counts of one stratum under one setting.
#[derive(Clone, Debug, Default)]
pub struct Tally {
    pub validity: ValidityCount,
    pub kinds: BTreeMap<&'static str, ValidityCount>,
    pub token: Hits,
    pub end_plain: Hits,
    pub end_scan: Hits,
    pub scan_by_end: u64,
    pub scan_inside: u64,
    /// Span misses by measure and `KaTeX` class id.
    pub misses: BTreeMap<(&'static str, String), u64>,
    pub ok: u64,
    pub none: u64,
    pub foreign: u64,
    pub crash: u64,
    pub e1: u64,
    pub e3: u64,
}

impl Tally {
    pub fn add(&mut self, row: &Row, setting: Setting, verdict: Verdict) {
        self.validity.add(verdict.validity);
        if let Some(kind) = row.kind {
            self.kinds.entry(kind).or_default().add(verdict.validity);
        }
        let missed = match verdict.span {
            SpanClass::Valid => {
                self.ok += 1;
                None
            }
            SpanClass::NoPosition => {
                self.none += 1;
                None
            }
            SpanClass::Foreign => {
                self.foreign += 1;
                None
            }
            SpanClass::Crash => {
                self.crash += 1;
                None
            }
            SpanClass::E1 => {
                self.e1 += 1;
                None
            }
            SpanClass::E3 => {
                self.e3 += 1;
                None
            }
            SpanClass::Token(hit) => {
                self.token.add(hit);
                (!hit).then_some("token")
            }
            SpanClass::EndPlain(hit) => {
                self.end_plain.add(hit);
                (!hit).then_some("end")
            }
            SpanClass::EndScan(how) => {
                self.end_scan.add(how.is_some());
                match how {
                    Some(ScanHit::EndDiagnostic) => self.scan_by_end += 1,
                    Some(ScanHit::Inside) => self.scan_inside += 1,
                    None => {}
                }
                how.is_none().then_some("end-scan")
            }
        };
        if let (Some(measure), Some(Record::Refused(refusal))) = (missed, row.record(setting)) {
            *self
                .misses
                .entry((measure, refusal.class.clone()))
                .or_default() += 1;
        }
    }

    pub fn merge(&mut self, other: &Self) {
        self.validity.merge(other.validity);
        for (kind, count) in &other.kinds {
            self.kinds.entry(kind).or_default().merge(*count);
        }
        self.token.merge(other.token);
        self.end_plain.merge(other.end_plain);
        self.end_scan.merge(other.end_scan);
        self.scan_by_end += other.scan_by_end;
        self.scan_inside += other.scan_inside;
        for (key, count) in &other.misses {
            *self.misses.entry(key.clone()).or_default() += count;
        }
        self.ok += other.ok;
        self.none += other.none;
        self.foreign += other.foreign;
        self.crash += other.crash;
        self.e1 += other.e1;
        self.e3 += other.e3;
    }

    /// Rows with a usable position, the exceptions among them.
    pub fn positioned(&self) -> u64 {
        self.token.rows + self.end_plain.rows + self.end_scan.rows + self.e1 + self.e3
    }
}

/// A named stratum and its tally per [`Setting`].
pub type Stratum = (String, [Tally; 2]);

/// The sum of the strata that `keep` picks, under one setting.
pub fn pooled(strata: &[Stratum], setting: Setting, keep: impl Fn(&str) -> bool) -> Tally {
    let mut sum = Tally::default();
    for (name, tallies) in strata {
        if keep(name) {
            sum.merge(&tallies[setting as usize]);
        }
    }
    sum
}

fn validity_line(out: &mut String, name: &str, c: ValidityCount) {
    let _ = writeln!(
        out,
        "  {name:<30}{:>7}{:>7}{:>8}{:>8}{:>9.2}%",
        c.rows,
        c.agree,
        c.over_strict,
        c.over_lenient,
        c.percent()
    );
}

fn span_line(out: &mut String, name: &str, t: &Tally) {
    let _ = writeln!(
        out,
        "  {name:<22}{:>18}{:>18}{:>18}{:>8}{:>8}",
        t.token, t.end_plain, t.end_scan, t.scan_by_end, t.scan_inside
    );
}

fn exclusion_line(out: &mut String, name: &str, t: &Tally) {
    let _ = writeln!(
        out,
        "  {name:<22}{:>7}{:>7}{:>8}{:>7}{:>5}{:>5}{:>12}",
        t.ok,
        t.none,
        t.foreign,
        t.crash,
        t.e1,
        t.e3,
        t.positioned()
    );
}

/// The report of section 4.4. A stratum named in `unpooled` is left out of
/// the pooled line.
pub fn report(strata: &[Stratum], unpooled: &[&str]) -> String {
    let mut out = String::new();
    for setting in Setting::ALL {
        let all = pooled(strata, setting, |_| true);
        let main = pooled(strata, setting, |name| !unpooled.contains(&name));
        let mut lines: Vec<(&str, &Tally)> = strata
            .iter()
            .map(|(name, t)| (name.as_str(), &t[setting as usize]))
            .collect();
        if strata.len() > 1 {
            lines.push(("pooled", &main));
            lines.push(("all", &all));
        }

        let _ = writeln!(out, "\n== setting {}", setting.name());
        let _ = writeln!(
            out,
            "validity\n  {:<30}{:>7}{:>7}{:>8}{:>8}{:>10}",
            "stratum / mutation kind", "rows", "agree", "strict+", "lenient+", "agreement"
        );
        for &(name, tally) in &lines {
            validity_line(&mut out, name, tally.validity);
            if name != "pooled" && name != "all" {
                for (kind, count) in &tally.kinds {
                    validity_line(&mut out, &format!("  {kind}"), *count);
                }
            }
        }
        let _ = writeln!(
            out,
            "spans (agree/rows)\n  {:<22}{:>18}{:>18}{:>18}{:>8}{:>8}",
            "stratum", "token", "end, no scan", "end, scan", "by end", "inside"
        );
        for &(name, tally) in &lines {
            span_line(&mut out, name, tally);
        }
        out.push_str("span misses by KaTeX class\n");
        for &(name, tally) in &lines {
            for measure in ["token", "end", "end-scan"] {
                let mut classes: Vec<_> = tally
                    .misses
                    .iter()
                    .filter(|((m, _), _)| *m == measure)
                    .map(|((_, class), &n)| (n, class.as_str()))
                    .collect();
                if classes.is_empty() {
                    continue;
                }
                classes.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)));
                let list: Vec<String> = classes.iter().map(|(n, c)| format!("{c} {n}")).collect();
                let _ = writeln!(out, "  {name} {measure}: {}", list.join(", "));
            }
        }
        let _ = writeln!(
            out,
            "exclusions\n  {:<22}{:>7}{:>7}{:>8}{:>7}{:>5}{:>5}{:>12}",
            "stratum", "ok", "none", "foreign", "crash", "E1", "E3", "positioned"
        );
        for &(name, tally) in &lines {
            exclusion_line(&mut out, name, tally);
        }
        let _ = writeln!(
            out,
            "exceptions of positioned rows: E1 {:.2}%, E3 {:.2}% (cap {EXCEPTION_CAP_PERCENT}%)",
            percent(all.e1, all.positioned().max(1)),
            percent(all.e3, all.positioned().max(1))
        );
    }
    out
}
