//! `check` against the corpus that real `KaTeX` labelled
//! (`docs/rust-checker-design.md`, sections 4 and 5). No Node is needed.
//!
//! ```sh
//! cargo test --release -p katex-complete --test differential -- --nocapture
//! ```

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

#[path = "support/compare.rs"]
mod compare;
#[path = "support/json.rs"]
mod json;

use compare::{
    Checker, EXCEPTION_CAP_PERCENT, REASONS, Row, Setting, Stratum, Tally, Validity, judge,
    parse_row, percent, pooled,
};
use json::{field, json_string};

/// The committed stratum files of `rust/fixtures/check/` and the fewest rows
/// each may have, a little under its size (design 4.1), so that a truncated
/// file fails. `build-expectations.mjs --check` compares the exact rows.
const STRATA: [(&str, usize); 6] = [
    ("corpus", 2_300),
    ("fixtures", 1_100),
    ("composed", 2_900),
    ("composed-definitions", 150),
    ("mutants-corpus", 4_300),
    ("mutants-composed", 6_600),
];
/// Printed, but not part of the pooled figure.
const UNPOOLED: [&str; 1] = ["composed-definitions"];
/// How many unlisted disagreements are printed per stratum.
const SHOWN: usize = 50;

// The gates. Zero over-lenient rows, the minimum row counts and the allow list
// always hold.
const GATE_EXCEPTION_CAP: bool = true;
/// Every disagreement is in `allow.jsonl`.
const GATE_ALL_LISTED: bool = true;
/// The pooled figure and the floors of section 5.1.
const GATE_VALIDITY: bool = true;
/// The span targets of section 5.2.
const GATE_SPANS: bool = true;

const POOLED_VALIDITY_MIN: f64 = 99.5;
const VALIDITY_FLOORS: [(&str, f64); 4] = [
    ("corpus", 99.5),
    ("composed", 99.5),
    ("mutants-corpus", 99.5),
    ("mutants-composed", 99.5),
];
const TOKEN_MIN: [(&str, f64); 2] = [("mutants-corpus", 98.53), ("mutants-composed", 98.55)];
/// Over both mutant strata.
const END_PLAIN_MIN: f64 = 99.08;
const END_SCAN_MIN: f64 = 99.08;

fn directory() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check")
}

/// One entry of `allow.jsonl`.
struct Allowed {
    line: usize,
    source: String,
    display: bool,
    settings: &'static [Setting],
    /// `"both"`: the settings that a row lacks are not missed.
    both: bool,
}

fn parse_allowed(line: &str, number: usize) -> Allowed {
    let fail = |what: &str| -> ! { panic!("allow.jsonl line {number}: {what}") };
    let line = line.trim();
    if !line.starts_with('{') || !line.ends_with('}') {
        fail("not a JSON object");
    }
    let string = |name| field(line, name).and_then(json_string);
    let source = string("source").unwrap_or_else(|| fail("no source"));
    let display = match field(line, "display") {
        Some(text) if text.starts_with("true") => true,
        Some(text) if text.starts_with("false") => false,
        _ => fail("no display"),
    };
    let (settings, both): (&[Setting], bool) = match string("strict").as_deref() {
        Some("both") => (&Setting::ALL, true),
        Some("default") => (&[Setting::Warn], false),
        Some("error") => (&[Setting::Error], false),
        _ => fail("strict is not both, default or error"),
    };
    let reason = string("reason").unwrap_or_else(|| fail("no reason"));
    if !REASONS.iter().any(|&(id, _)| id == reason) {
        fail("unknown reason");
    }
    if reason == "other" && string("note").is_none_or(|note| note.trim().is_empty()) {
        fail("reason \"other\" needs a note");
    }
    Allowed {
        line: number,
        source,
        display,
        settings,
        both,
    }
}

/// The entries, none if there is no file.
fn allow_list() -> Vec<Allowed> {
    let path = directory().join("allow.jsonl");
    if !path.exists() {
        return Vec::new();
    }
    std::fs::read_to_string(&path)
        .expect("allow.jsonl can be read")
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(i, line)| parse_allowed(line, i + 1))
        .collect()
}

/// Whether an entry's row agreed, for each setting that any stratum has it
/// under.
type Seen = BTreeMap<(String, bool), BTreeMap<Setting, bool>>;

#[derive(Default)]
struct Run {
    strata: Vec<Stratum>,
    listings: String,
    /// Every over-lenient row, once per setting, listed or not.
    over_lenient: Vec<String>,
    unlisted: u64,
    listed: u64,
    /// The listed rows of the allow list that a stratum has.
    seen: Seen,
}

/// The rows of one stratum file.
fn load_rows(name: &str, text: &str) -> Vec<Row> {
    let rows: Vec<Row> = text
        .lines()
        .enumerate()
        .map(|(i, line)| {
            parse_row(line).unwrap_or_else(|| panic!("{name}.jsonl line {}: not a row", i + 1))
        })
        .collect();
    let min = STRATA.iter().find(|s| s.0 == name).map_or(1, |s| s.1);
    assert!(
        rows.len() >= min,
        "{name}: {} rows, fewer than {min}",
        rows.len()
    );
    rows
}

fn run_stratum(run: &mut Run, checker: &Checker, name: &str, rows: &[Row], allowed: &[Allowed]) {
    let mut tallies = [Tally::default(), Tally::default()];
    let (mut shown, mut unlisted) = (0, 0);
    let mut listing = String::new();
    for (i, row) in rows.iter().enumerate() {
        let key = (row.source.clone(), row.display);
        let entries: Vec<&Allowed> = allowed
            .iter()
            .filter(|a| a.display == row.display && a.source == row.source)
            .collect();
        for setting in Setting::ALL {
            let Some((verdict, diagnostics)) = judge(checker, row, setting) else {
                continue;
            };
            tallies[setting as usize].add(row, setting, verdict);
            let agrees = verdict.validity == Validity::Agree;
            if !entries.is_empty() {
                run.seen
                    .entry(key.clone())
                    .or_default()
                    .insert(setting, agrees);
            }
            if agrees {
                continue;
            }
            let listed = entries.iter().any(|a| a.settings.contains(&setting));
            if listed {
                run.listed += 1;
            } else {
                unlisted += 1;
            }
            let lenient = verdict.validity == Validity::OverLenient;
            if !lenient && (listed || shown == SHOWN) {
                continue;
            }
            let record = row.record(setting).expect("judged");
            let first = diagnostics.first().map_or_else(
                || "accepted".to_owned(),
                |d| format!("{:?} {}..{}", d.kind, d.span.start, d.span.end),
            );
            let what = format!(
                "{:?} display={} {}: KaTeX {record}; Rust {first}",
                row.source,
                row.display,
                setting.name()
            );
            // Never cut off by the allow list or by the listing budget.
            if lenient {
                let note = if listed { " (allow-listed)" } else { "" };
                let line = i + 1;
                run.over_lenient
                    .push(format!("  {name}.jsonl line {line}: {what}{note}"));
            } else {
                shown += 1;
                let _ = writeln!(listing, "  {what}");
            }
        }
    }
    if unlisted > 0 {
        let _ = writeln!(
            run.listings,
            "\n{name}: {unlisted} unlisted disagreements, {shown} of the over-strict:\n{listing}"
        );
    }
    run.unlisted += unlisted;
    run.strata.push((name.to_owned(), tallies));
}

/// Entries that are stale or name no committed row.
fn check_allow_list(allowed: &[Allowed], seen: &Seen, failures: &mut Vec<String>) {
    let mut listed = BTreeMap::new();
    for entry in allowed {
        let line = entry.line;
        let Some(settings) = seen.get(&(entry.source.clone(), entry.display)) else {
            failures.push(format!("allow.jsonl line {line}: not a committed row"));
            continue;
        };
        for &setting in entry.settings {
            let key = (&entry.source, entry.display, setting);
            if let Some(other) = listed.insert(key, line) {
                failures.push(format!("allow.jsonl line {line}: repeats line {other}"));
            }
            match settings.get(&setting) {
                Some(true) => failures.push(format!(
                    "allow.jsonl line {line}: now agrees under {}",
                    setting.name()
                )),
                None if !entry.both => failures.push(format!(
                    "allow.jsonl line {line}: the row has no {} setting",
                    setting.name()
                )),
                _ => {}
            }
        }
    }
}

fn at_least(failures: &mut Vec<String>, what: &str, got: f64, min: f64) {
    if got < min {
        failures.push(format!("{what}: {got:.2}% is below {min}%"));
    }
}

fn check_gates(run: &Run, failures: &mut Vec<String>) {
    if !run.over_lenient.is_empty() {
        failures.push(format!(
            "{} over-lenient rows:\n{}",
            run.over_lenient.len(),
            run.over_lenient.join("\n")
        ));
    }
    if GATE_ALL_LISTED && run.unlisted > 0 {
        failures.push(format!("{} unlisted disagreements", run.unlisted));
    }
    for setting in Setting::ALL {
        let under = setting.name();
        let all = pooled(&run.strata, setting, |_| true);
        if GATE_EXCEPTION_CAP {
            for (id, rows) in [("E1", all.e1), ("E3", all.e3)] {
                let share = percent(rows, all.positioned().max(1));
                if share > EXCEPTION_CAP_PERCENT {
                    failures.push(format!("{under}: {id} covers {share:.2}%"));
                }
            }
        }
        let one = |name: &str| pooled(&run.strata, setting, |n| n == name);
        if GATE_VALIDITY {
            let main = pooled(&run.strata, setting, |n| !UNPOOLED.contains(&n));
            let what = format!("{under}: pooled validity");
            at_least(
                failures,
                &what,
                main.validity.percent(),
                POOLED_VALIDITY_MIN,
            );
            for (name, min) in VALIDITY_FLOORS {
                let what = format!("{under}: {name} validity");
                at_least(failures, &what, one(name).validity.percent(), min);
            }
        }
        if GATE_SPANS {
            for (name, min) in TOKEN_MIN {
                let what = format!("{under}: {name} token spans");
                at_least(failures, &what, one(name).token.percent(), min);
            }
            let mutants = pooled(&run.strata, setting, |n| n.starts_with("mutants-"));
            let plain = format!("{under}: end spans without scan");
            at_least(failures, &plain, mutants.end_plain.percent(), END_PLAIN_MIN);
            let scan = format!("{under}: end spans with scan");
            at_least(failures, &scan, mutants.end_scan.percent(), END_SCAN_MIN);
        }
    }
}

#[test]
fn check_agrees_with_katex() {
    let allowed = allow_list();
    let checker = Checker::new();
    let mut run = Run::default();
    for (name, _) in STRATA {
        let path = directory().join(format!("{name}.jsonl"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}.jsonl: {e}"));
        run_stratum(&mut run, &checker, name, &load_rows(name, &text), &allowed);
    }

    println!("{}", run.listings);
    println!("{}", compare::report(&run.strata, &UNPOOLED));
    println!(
        "disagreements: {} listed, {} unlisted (counted per setting)",
        run.listed, run.unlisted
    );

    let mut failures = Vec::new();
    check_allow_list(&allowed, &run.seen, &mut failures);
    check_gates(&run, &mut failures);
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// A row that `check` accepts and the record says `KaTeX` refuses.
#[cfg(test)]
const LENIENT: &str = r#"{"source":"zzlenient","display":false,"warn":["token",0,1,"other"]}"#;

/// A row that `check` refuses and the record says `KaTeX` renders.
#[cfg(test)]
const STRICT: &str = r#"{"source":"x^","display":false,"warn":["ok"]}"#;

#[test]
fn every_over_lenient_row_is_named_in_the_failure() {
    // More over-strict rows than are listed come first, and the last
    // over-lenient row is allow-listed.
    let listed = LENIENT.replace("zzlenient", "zzlisted");
    let mut lines = vec![STRICT; SHOWN];
    lines.extend([LENIENT, listed.as_str()]);
    let allowed = [parse_allowed(
        r#"{"source":"zzlisted","display":false,"strict":"both","reason":"cd"}"#,
        1,
    )];
    let mut run = Run::default();
    let rows = load_rows("synthetic", &lines.join("\n"));
    run_stratum(&mut run, &Checker::new(), "synthetic", &rows, &allowed);
    let mut failures = Vec::new();
    check_gates(&run, &mut failures);
    let failures = failures.join("\n");
    for source in ["zzlenient", "zzlisted"] {
        assert!(failures.contains(source), "{source} in:\n{failures}");
    }
}

#[test]
#[should_panic(expected = "allow.jsonl line 3: not a JSON object")]
fn an_allow_line_that_is_not_an_object_is_refused() {
    parse_allowed(
        r#"garbage "source":"x" "display":false "strict":"both" "reason":"cd""#,
        3,
    );
}

#[test]
#[should_panic(expected = "corpus: 1 rows, fewer than")]
fn a_truncated_stratum_is_refused() {
    load_rows("corpus", STRICT);
}
