//! `katex-eval`, the evaluation harness (`docs/rust-release-design.md`,
//! section 4).
//!
//! ```text
//! katex-eval cut [--sim | --keys] --formulas FILE --out FOLDER
//! katex-eval cut [--sim] --stdin
//! katex-eval run | simulate | score | compare ...
//! ```
//!
//! With `--stdin` the formulas may be private (section 9): no file is read or
//! written, stdout holds the rows, stderr holds counts, and no message quotes
//! the input.

mod case;
mod compare;
mod cut;
mod run;
mod score;
mod simulate;

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::panic;
use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;

use crate::case::{
    Formula, assign_units, hex, near_key, read_formulas, sha256, token_key, unit_sizes,
};
use crate::cut::{Cut, candidates, cut, sim_points};

const USAGE: &str = "usage: katex-eval cut [--sim | --keys] --formulas FILE --out FOLDER\n       \
                     katex-eval cut [--sim] --stdin\n       \
                     katex-eval run | simulate | score | compare ...";

/// A case as one line of `cut --stdin`.
#[derive(Serialize)]
struct Line<'a> {
    input: &'a case::Input,
    gold: &'a case::Gold,
}

/// A row of `keys.jsonl`: what the manifest says of a formula.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Keys<'a> {
    formula: &'a str,
    token_key_sha256: String,
    unit: &'a str,
    split: &'a str,
}

#[derive(Default)]
struct Options<'a> {
    stdin: bool,
    sim: bool,
    keys: bool,
    formulas: Option<&'a str>,
    out: Option<&'a str>,
}

fn options(args: &[String]) -> Result<Options<'_>, String> {
    let mut options = Options::default();
    let mut args = args.iter().map(String::as_str);
    if args.next() != Some("cut") {
        return Err(USAGE.to_owned());
    }
    while let Some(argument) = args.next() {
        match argument {
            "--stdin" => options.stdin = true,
            "--sim" => options.sim = true,
            "--keys" => options.keys = true,
            "--formulas" => options.formulas = args.next(),
            "--out" => options.out = args.next(),
            _ => return Err(USAGE.to_owned()),
        }
    }
    let files = options.formulas.is_some() || options.out.is_some() || options.keys;
    let complete = options.formulas.is_some() && options.out.is_some();
    if (options.stdin && files) || (!options.stdin && !complete) || (options.sim && options.keys) {
        return Err(USAGE.to_owned());
    }
    Ok(options)
}

/// Rows as JSON lines, ended by `\n` on every platform.
fn lines<T: Serialize>(rows: impl IntoIterator<Item = T>) -> Result<String, String> {
    let mut text = String::new();
    for row in rows {
        text += &serde_json::to_string(&row).map_err(|_| "a row cannot be written".to_owned())?;
        text.push('\n');
    }
    Ok(text)
}

fn counts(formulas: usize, result: &Cut) -> String {
    use std::fmt::Write as _;
    let mut text = format!("formulas {formulas}\ncases {}\n", result.gold.len());
    text += "class supply cases (in fill order)\n";
    for (class, supply, taken) in &result.counts {
        let _ = writeln!(text, "{} {supply} {taken}", class.name());
    }
    text
}

/// The sizes of the split units, as counts only.
fn units(formulas: &[Formula]) -> String {
    let sizes = unit_sizes(formulas);
    let largest = sizes.keys().next_back().copied().unwrap_or(0);
    let permille = (largest * 1000 + formulas.len() / 2)
        .checked_div(formulas.len())
        .unwrap_or(0);
    let histogram: Vec<String> = sizes.iter().map(|(s, n)| format!("{s}:{n}")).collect();
    format!(
        "units {}\nlargest unit {largest} formulas ({}.{}%)\nunit sizes (formulas:units) {}\n",
        sizes.values().sum::<usize>(),
        permille / 10,
        permille % 10,
        histogram.join(" ")
    )
}

/// Lexes and cuts each formula on its own, so that a panic names its row and
/// nothing else.
fn probe(formulas: &[Formula]) -> Result<(), String> {
    panic::set_hook(Box::new(|_| {}));
    let failed = formulas.iter().position(|formula| {
        panic::catch_unwind(|| (candidates(&formula.source), near_key(&formula.source))).is_err()
    });
    let _ = panic::take_hook();
    failed.map_or(Ok(()), |index| Err(format!("panic at row {}", index + 1)))
}

fn cut_command(
    args: &[String],
    input: impl BufRead,
    output: &mut impl Write,
    log: &mut impl Write,
) -> Result<(), String> {
    let options = options(args)?;
    let mut formulas = match options.formulas {
        Some(path) => {
            let file = fs::File::open(path).map_err(|e| format!("cannot open {path}: {e}"))?;
            read_formulas(BufReader::new(file))?
        }
        None => read_formulas(input)?,
    };
    if options.stdin {
        probe(&formulas)?;
    }
    assign_units(&mut formulas);
    let written = |_: io::Error| "cannot write".to_owned();

    let mut files: Vec<(&str, String)> = Vec::new();
    let (text, summary) = if options.sim {
        let points = sim_points(&formulas);
        let text = lines(points.iter().map(|point| &point.input))?;
        let summary = format!("formulas {}\nprefixes {}\n", formulas.len(), points.len());
        files.push(("sim-inputs.jsonl", text.clone()));
        (text, summary)
    } else {
        let result = cut(&formulas);
        let pairs = result.inputs.iter().zip(&result.gold);
        let text = lines(pairs.map(|(input, gold)| Line { input, gold }))?;
        files.push(("inputs.jsonl", lines(&result.inputs)?));
        files.push(("gold.jsonl", lines(&result.gold)?));
        (text, counts(formulas.len(), &result))
    };
    let summary = summary + &units(&formulas);

    let Some(out) = options.out else {
        output.write_all(text.as_bytes()).map_err(written)?;
        return log.write_all(summary.as_bytes()).map_err(written);
    };
    if options.keys {
        let keys = lines(formulas.iter().map(|formula| Keys {
            formula: &formula.id,
            token_key_sha256: hex(sha256(token_key(&formula.source).as_bytes())),
            unit: &formula.unit,
            split: &formula.split,
        }))?;
        files = vec![("keys.jsonl", keys)];
    }
    fs::create_dir_all(out).map_err(|e| format!("cannot make {out}: {e}"))?;
    for (name, text) in files {
        let path = Path::new(out).join(name);
        fs::write(&path, &text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        let digest = hex(sha256(text.as_bytes()));
        writeln!(output, "{name} sha256 {digest}").map_err(written)?;
    }
    output.write_all(summary.as_bytes()).map_err(written)
}

/// Sends the other subcommands to their modules.
fn dispatch(
    args: &[String],
    input: impl BufRead,
    output: &mut impl Write,
    log: &mut impl Write,
) -> Result<(), String> {
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("run") => run::command(rest, input, output, log),
        Some("simulate") => simulate::command(rest, input, output, log),
        Some("score") => score::command(rest, input, output),
        Some("compare") => compare::command(rest, output),
        _ => cut_command(args, input, output, log),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut output = io::stdout().lock();
    let mut log = io::stderr().lock();
    match dispatch(&args, io::stdin().lock(), &mut output, &mut log) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(log, "{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::cut_command as run;

    const ROWS: &str = "{\"source\":\"\\\\frac{a}{b} + \\\\sqrt{x}\",\"display\":true}\n\
                        {\"source\":\"\\\\sum_{i=1}^{n} \\\\alpha_i\"}\n\
                        {\"source\":\"\\\\int_0^1 f(t)\\\\,dt\"}\n\
                        {\"source\":\"\\\\left( \\\\beta \\\\right)^2\"}\n";

    fn call(args: &[&str], input: &str) -> (Result<(), String>, String, String) {
        let args: Vec<String> = args.iter().map(|&a| a.to_owned()).collect();
        let (mut output, mut log) = (Vec::new(), Vec::new());
        let result = run(&args, input.as_bytes(), &mut output, &mut log);
        (
            result,
            String::from_utf8(output).unwrap(),
            String::from_utf8(log).unwrap(),
        )
    }

    #[test]
    fn stdin_mode_writes_rows_to_stdout_and_counts_to_stderr() {
        let (result, output, log) = call(&["cut", "--stdin"], ROWS);
        result.unwrap();
        assert_ne!(output, "");
        for line in output.lines() {
            let row: serde_json::Value = serde_json::from_str(line).unwrap();
            let keys = |v: &serde_json::Value| -> Vec<String> {
                v.as_object().unwrap().keys().cloned().collect()
            };
            // What a producer sees names no class, target or formula.
            assert_eq!(keys(&row["input"]), ["display", "id", "prefix", "trigger"]);
            assert_eq!(row["input"]["id"], row["gold"]["id"]);
            assert_eq!(keys(&row["gold"]).len(), 8);
        }
        assert!(log.starts_with("formulas 4\ncases "), "{log}");
        assert!(!log.contains('\\'), "{log}");
        assert!(
            log.contains("\nunits 4\nlargest unit 1 formulas (25.0%)\n"),
            "{log}"
        );
        assert_eq!(call(&["cut", "--stdin"], ROWS).1, output);

        let (result, prefixes, _) = call(&["cut", "--sim", "--stdin"], ROWS);
        result.unwrap();
        for line in prefixes.lines() {
            assert!(line.starts_with("{\"id\":\"s-"), "{line}");
        }
    }

    #[test]
    fn stdin_mode_takes_no_file_and_quotes_no_input() {
        for extra in [&["--out", "x"][..], &["--formulas", "x"], &["--keys"]] {
            let args = [&["cut", "--stdin"][..], extra].concat();
            assert!(call(&args, ROWS).0.unwrap_err().starts_with("usage"));
        }
        let (result, output, log) = call(&["cut", "--stdin"], "CANARY\n");
        assert_eq!(result.unwrap_err(), "line 1: not a formula row");
        assert_eq!((output.as_str(), log.as_str()), ("", ""));
    }

    #[test]
    fn files_are_written_and_a_rerun_writes_the_same_bytes() {
        let base = std::env::temp_dir().join(format!("katex-eval-test-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let formulas = base.join("formulas.jsonl");
        std::fs::write(&formulas, ROWS).unwrap();
        let formulas = formulas.to_str().unwrap();
        let read = |folder: &str| {
            let folder = base.join(folder);
            let out = folder.to_str().unwrap();
            for flag in [None, Some("--sim"), Some("--keys")] {
                let mut args = vec!["cut", "--formulas", formulas, "--out", out];
                args.extend(flag);
                call(&args, "").0.unwrap();
            }
            [
                "inputs.jsonl",
                "gold.jsonl",
                "sim-inputs.jsonl",
                "keys.jsonl",
            ]
            .map(|name| std::fs::read_to_string(folder.join(name)).unwrap())
        };
        let (first, second) = (read("one"), read("two"));
        std::fs::remove_dir_all(&base).unwrap();
        assert_eq!(first, second);
        assert!(first.iter().all(|text| !text.contains('\r')));
        assert_eq!(first[3].lines().count(), 4);
    }
}
