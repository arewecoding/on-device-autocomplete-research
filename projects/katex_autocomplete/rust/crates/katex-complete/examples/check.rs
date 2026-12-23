//! Compares `check` with `KaTeX` on the rows of standard input, in the format
//! of `rust/fixtures/check/` (`docs/rust-checker-design.md`, section 4.3).
//!
//! ```sh
//! cargo run --release --example check -- [--show-sources] < rows.jsonl
//! ```
//!
//! The rows may be note formulas, so only row numbers, class ids and counts are
//! written: one line per validity disagreement and then the report. Only
//! `--show-sources`, for fresh seeds, adds the formulas. A panic names its row
//! and nothing else. The exit status says whether the input could be read, not
//! whether it agreed.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "../tests/support/compare.rs"]
mod compare;
#[path = "../tests/support/json.rs"]
mod json;

use compare::{Checker, Record, Setting, Stratum, Validity, judge, parse_row};

/// The line that is being read or checked, from one.
static ROW: AtomicUsize = AtomicUsize::new(0);

fn main() -> ExitCode {
    // The default hook prints the message, which can quote the input.
    std::panic::set_hook(Box::new(|_| {
        eprintln!("panic at row {}", ROW.load(Ordering::Relaxed));
    }));
    let mut show_sources = false;
    for arg in std::env::args().skip(1) {
        if arg == "--show-sources" {
            show_sources = true;
        } else {
            eprintln!("usage: check [--show-sources] < rows.jsonl");
            return ExitCode::FAILURE;
        }
    }
    match run(show_sources) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(bad) => {
            eprintln!("{bad} lines are not rows");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("row {}: {:?}", ROW.load(Ordering::Relaxed), error.kind());
            ExitCode::FAILURE
        }
    }
}

/// Returns how many lines could not be read as rows.
fn run(show_sources: bool) -> io::Result<usize> {
    let checker = Checker::new();
    let mut strata: [Stratum; 1] = [("stdin".to_owned(), Default::default())];
    let mut out = io::stdout().lock();
    let mut bad = 0;
    for (index, line) in io::stdin().lock().lines().enumerate() {
        let number = index + 1;
        ROW.store(number, Ordering::Relaxed);
        let line = line?;
        // Windows PowerShell may start a pipe with a byte order mark.
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.is_empty() {
            continue;
        }
        let Some(row) = parse_row(line) else {
            writeln!(out, "row {number}: not a row")?;
            bad += 1;
            continue;
        };
        for setting in Setting::ALL {
            let Some((verdict, diagnostics)) = judge(&checker, &row, setting) else {
                continue;
            };
            strata[0].1[setting as usize].add(&row, setting, verdict);
            let what = match verdict.validity {
                Validity::Agree => continue,
                Validity::OverStrict => "over-strict",
                Validity::OverLenient => "over-lenient",
            };
            let katex = match row.record(setting) {
                Some(Record::Refused(refusal)) => refusal.class.as_str(),
                _ => "ok",
            };
            let rust = diagnostics
                .first()
                .map_or_else(|| "accepted".to_owned(), |d| format!("{:?}", d.kind));
            write!(
                out,
                "row {number} {}: {what}, KaTeX {katex}, Rust {rust}",
                setting.name()
            )?;
            if show_sources {
                write!(out, ", display={} {:?}", row.display, row.source)?;
            }
            writeln!(out)?;
        }
    }
    writeln!(out, "{}", compare::report(&strata, &[]))?;
    Ok(bad)
}
