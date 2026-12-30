//! `katex-eval` end to end, on a few of the seed formulas.

use std::fmt::Write as _;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

const SEED: &str = include_str!("../../../fixtures/eval/seed/formulas.jsonl");

/// An empty folder that is removed when dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("katex-eval-{name}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn eval(folder: &Path, args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_katex-eval"))
        .args(args)
        .current_dir(folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_owned();
    // A usage error ends the child before it has read its input.
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    output
}

fn ok(folder: &Path, args: &[&str], input: &str) -> String {
    let output = eval(folder, args, input);
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{args:?}: {log}");
    String::from_utf8(output.stdout).unwrap()
}

fn rows(text: &str) -> Vec<Value> {
    text.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Rows as JSON lines.
fn jsonl(rows: impl IntoIterator<Item = impl std::fmt::Display>) -> String {
    rows.into_iter().fold(String::new(), |mut text, row| {
        let _ = writeln!(text, "{row}");
        text
    })
}

fn formulas(count: usize) -> String {
    jsonl(SEED.lines().take(count))
}

fn score(set: &Path, predictions: &str) -> Value {
    fs::write(set.join("predictions.jsonl"), predictions).unwrap();
    let args = [
        "score",
        "--set",
        ".",
        "--predictions",
        "predictions.jsonl",
        "--out",
        "score.json",
    ];
    ok(set, &args, "");
    serde_json::from_str(&fs::read_to_string(set.join("score.json")).unwrap()).unwrap()
}

#[test]
fn a_gold_producer_hits_always_and_an_empty_one_abstains() {
    let folder = Folder::new("gold");
    let set = folder.0.as_path();
    fs::write(set.join("formulas.jsonl"), formulas(60)).unwrap();
    ok(
        set,
        &["cut", "--formulas", "formulas.jsonl", "--out", "."],
        "",
    );
    let sources: Vec<Value> = rows(&formulas(60));
    let mut planted = String::new();
    let gold = rows(&fs::read_to_string(set.join("gold.jsonl")).unwrap());
    for gold in &gold {
        let formula = sources.iter().find(|f| f["id"] == gold["formula"]).unwrap();
        let number = |key: &str| usize::try_from(gold[key].as_u64().unwrap()).unwrap();
        let (at, from) = (number("cursor"), number("goldFrom"));
        let end = from + gold["target"].as_str().unwrap().len();
        let text = &formula["source"].as_str().unwrap()[at..end];
        let candidate = json!({"start": at, "end": at, "text": text});
        let _ = writeln!(
            planted,
            "{}",
            json!({"id": gold["id"], "candidates": [candidate]})
        );
    }
    let result = score(set, &planted);
    // Rows that `run` did not write are the raw track.
    assert_eq!(result["producer"], json!("file"));
    let all = &result["metrics"]["all"]["all"];
    assert_eq!(all["n"], json!(gold.len()));
    assert_eq!(all["hit@1"], json!(1.0));
    assert_eq!(all["abstention"], json!(0.0));
    assert_eq!(result["malformed"], json!(0));
    assert_eq!(result["invalid"], Value::Null);
    assert!(result["set"]["gold.jsonl"].is_string());

    let empty = jsonl(
        gold.iter()
            .map(|g| json!({"id": g["id"], "candidates": []})),
    );
    let result = score(set, &(empty + "{\"id\":\n"));
    assert_eq!(result["metrics"]["all"]["all"]["abstention"], json!(1.0));
    assert_eq!(result["malformed"], json!(1));

    // A manifest that says otherwise stops the scorer.
    let manifest = json!({"files": {"gold.jsonl": "0"}});
    fs::write(set.join("manifest.json"), manifest.to_string()).unwrap();
    let args = [
        "score",
        "--set",
        ".",
        "--predictions",
        "predictions.jsonl",
        "--out",
        "score.json",
    ];
    let output = eval(set, &args, "");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("does not match"));
}

#[test]
fn stdin_mode_runs_scores_and_simulates_without_writing_a_file() {
    let folder = Folder::new("stdin");
    let empty = folder.0.as_path();
    let formulas = formulas(20);
    let cases = ok(empty, &["cut", "--stdin"], &formulas);
    let inputs = jsonl(rows(&cases).iter().map(|case| &case["input"]));
    let predictions = ok(empty, &["run", "--producer", "engine", "--stdin"], &inputs);
    assert_eq!(rows(&predictions).len(), rows(&cases).len());
    let simulated = ok(empty, &["simulate", "--stdin"], &formulas);
    let simulated: Value = serde_json::from_str(&simulated).unwrap();
    assert!(simulated["keys"].as_u64() < simulated["chars"].as_u64());
    let stream = [formulas.as_str(), &cases, &predictions].concat();
    let scored: Value = serde_json::from_str(&ok(empty, &["score", "--stdin"], &stream)).unwrap();
    assert_eq!(
        scored["metrics"]["all"]["all"]["n"],
        json!(rows(&cases).len())
    );
    assert_eq!(
        (&scored["malformed"], &scored["missing"]),
        (&json!(0), &json!(0))
    );
    assert_eq!(fs::read_dir(empty).unwrap().count(), 0);

    // Neither takes a file with `--stdin`, and no message quotes the input.
    for command in ["run", "simulate", "score"] {
        let mut args = vec![command, "--stdin", "--out", "x"];
        if command == "run" {
            args.extend(["--producer", "engine"]);
        }
        let output = eval(empty, &args, "CANARY\n");
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).starts_with("usage"));
    }
    for args in [
        &["run", "--producer", "engine", "--stdin"][..],
        &["simulate", "--stdin"],
    ] {
        let output = eval(empty, args, "CANARY\n");
        assert!(!output.status.success());
        assert!(!String::from_utf8_lossy(&output.stderr).contains("CANARY"));
    }
    assert_eq!(fs::read_dir(empty).unwrap().count(), 0);
}

#[test]
fn an_external_producer_is_simulated_and_compared_from_files() {
    let folder = Folder::new("compare");
    let set = folder.0.as_path();
    fs::write(set.join("formulas.jsonl"), formulas(20)).unwrap();
    ok(
        set,
        &["cut", "--formulas", "formulas.jsonl", "--out", "."],
        "",
    );
    let run = [
        "run",
        "--producer",
        "engine",
        "--inputs",
        "inputs.jsonl",
        "--out",
        "predictions.jsonl",
    ];
    ok(set, &run, "");
    let simulate = [
        "simulate",
        "--formulas",
        "formulas.jsonl",
        "--out",
        "sim.json",
    ];
    ok(set, &simulate, "");
    // An empty external producer saves nothing.
    fs::write(set.join("none.jsonl"), "").unwrap();
    let raw = [&simulate[..4], &["raw.json", "--predictions", "none.jsonl"]].concat();
    ok(set, &raw, "");
    let read = |name: &str| -> Value {
        serde_json::from_str(&fs::read_to_string(set.join(name)).unwrap()).unwrap()
    };
    assert_eq!(read("raw.json")["keys"], read("raw.json")["chars"]);

    // A file keyed by the ids of `cut --sim` is used: each prefix is answered
    // with the rest of a formula that starts with it.
    ok(
        set,
        &["cut", "--sim", "--formulas", "formulas.jsonl", "--out", "."],
        "",
    );
    let sources = rows(&formulas(20));
    let sim_inputs = rows(&fs::read_to_string(set.join("sim-inputs.jsonl")).unwrap());
    let planted = jsonl(sim_inputs.iter().map(|input| {
        let prefix = input["prefix"].as_str().unwrap();
        let rest = sources
            .iter()
            .find_map(|f| f["source"].as_str().unwrap().strip_prefix(prefix))
            .unwrap();
        let at = prefix.len();
        json!({"id": input["id"], "candidates": [{"start": at, "end": at, "text": rest}]})
    }));
    fs::write(set.join("planted.jsonl"), planted).unwrap();
    let raw = [
        &simulate[..4],
        &["planted.json", "--predictions", "planted.jsonl"],
    ]
    .concat();
    ok(set, &raw, "");
    let planted = read("planted.json");
    assert!(
        planted["keys"].as_u64() < planted["chars"].as_u64(),
        "{planted}"
    );

    let score = [
        "score",
        "--set",
        ".",
        "--predictions",
        "predictions.jsonl",
        "--sim",
        "sim.json",
        "--out",
        "engine.score.json",
    ];
    ok(set, &score, "");
    let scored = read("engine.score.json");
    assert_eq!(
        (&scored["producer"], &scored["sim"]["producer"]),
        (&json!("engine"), &json!("engine"))
    );
    let report = ok(
        set,
        &["compare", "engine.score.json", "engine.score.json"],
        "",
    );
    assert!(
        report.ends_with("verdict: the model does not beat the engine\n"),
        "{report}"
    );
}

#[test]
fn command_only_is_added_on_request_and_leaves_the_rest_as_it_was() {
    let folder = Folder::new("command-only");
    let formulas = formulas(20);
    let simulate =
        |args: &[&str]| -> Value { serde_json::from_str(&ok(&folder.0, args, &formulas)).unwrap() };
    let plain = simulate(&["simulate", "--stdin"]);
    let mut asked = simulate(&["simulate", "--command-only", "--stdin"]);
    let only = asked
        .as_object_mut()
        .unwrap()
        .remove("commandOnly")
        .unwrap();
    assert_eq!(asked, plain);
    assert_eq!(only["chars"], plain["chars"]);
    assert!(only["keys"].as_u64() < only["chars"].as_u64(), "{only}");
    // The seed formulas are of no headline stratum.
    assert_eq!(only["headline"], Value::Null);
}

#[test]
fn command_only_sums_the_headline_strata_apart() {
    let folder = Folder::new("command-only-headline");
    let only = |formulas: &[Value]| -> Value {
        let args = ["simulate", "--command-only", "--stdin"];
        let output = ok(&folder.0, &args, &jsonl(formulas));
        serde_json::from_str::<Value>(&output).unwrap()["commandOnly"].take()
    };
    let mut mixed = rows(&formulas(40));
    for (index, formula) in mixed.iter_mut().enumerate() {
        if index % 2 == 0 {
            formula["origin"] = ["scipy", "sklearn"][index / 2 % 2].into();
        }
    }
    let headline: Vec<Value> = mixed.iter().step_by(2).cloned().collect();
    let (all, apart) = (only(&mixed), only(&headline));
    for key in ["chars", "keys", "ksr"] {
        assert_eq!(all["headline"][key], apart[key], "{key}");
    }
    assert!(apart["chars"].as_u64() > Some(0), "{apart}");
    assert!(apart["chars"].as_u64() < all["chars"].as_u64(), "{all}");
}
