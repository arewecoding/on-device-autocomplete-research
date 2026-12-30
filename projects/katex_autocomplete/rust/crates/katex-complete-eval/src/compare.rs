//! Whether the model beats the engine (`docs/rust-release-design.md`, R10):
//! a paired bootstrap over split units, on `test`, on two score outputs of the
//! product track: a base of producer `engine` and a model of `engine` or
//! `engine+extra`, in the cases and in the simulation. Other files are
//! reported and never beat the engine.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::Write;

use serde::Deserialize;
use serde_json::Value;

use crate::score::{CaseResult, ENGINE, ENGINE_EXTRA};

const RESAMPLES: usize = 2_000;
const SEED: u64 = 0x6b61_7465_7865_7661;
/// The non-inferiority margin.
const MARGIN: f64 = 0.03;
/// The fewest test cases a group needs to be judged.
const FEWEST: usize = 30;

#[derive(Deserialize)]
#[allow(clippy::struct_field_names)] // The name in the files.
struct Formula {
    formula: String,
    unit: String,
    split: String,
    chars: usize,
    keys: usize,
}

#[derive(Deserialize)]
struct Sim {
    #[serde(default)]
    producer: String,
    formulas: Vec<Formula>,
}

#[derive(Deserialize)]
struct Score {
    #[serde(default)]
    producer: String,
    cases: Vec<CaseResult>,
    /// Filled in by the validity check.
    invalid: Option<u64>,
    sim: Option<Sim>,
    #[serde(default)]
    set: Value,
}

/// A ratio per split unit, for the engine and for the model: the two
/// numerators over one denominator each.
struct Ratio {
    name: String,
    /// Per unit: numerator and denominator of the engine, then of the model.
    units: Vec<[f64; 4]>,
}

impl Ratio {
    fn new(name: &str, units: usize) -> Self {
        Self {
            name: name.to_owned(),
            units: vec![[0.0; 4]; units],
        }
    }

    /// Model less engine over the drawn units; `None` without a denominator.
    fn difference(&self, drawn: &[usize]) -> Option<f64> {
        let mut sum = [0.0; 4];
        for &unit in drawn {
            for (total, value) in sum.iter_mut().zip(self.units[unit]) {
                *total += value;
            }
        }
        (sum[1] > 0.0 && sum[3] > 0.0).then(|| sum[2] / sum[3] - sum[0] / sum[1])
    }

    fn count(&self) -> f64 {
        self.units.iter().map(|unit| unit[1]).sum()
    }
}

/// `SplitMix64`.
fn next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The 2.5th and 97.5th percentile of each ratio's difference.
fn bootstrap(ratios: &[Ratio], units: usize) -> Vec<(f64, f64)> {
    let mut state = SEED;
    let mut seen: Vec<Vec<f64>> = vec![Vec::new(); ratios.len()];
    let mut drawn = vec![0; units];
    for _ in 0..RESAMPLES {
        for unit in &mut drawn {
            #[allow(clippy::cast_possible_truncation)] // Below `units`.
            let at = (next(&mut state) % units.max(1) as u64) as usize;
            *unit = at;
        }
        for (ratio, seen) in ratios.iter().zip(&mut seen) {
            seen.extend(ratio.difference(&drawn));
        }
    }
    seen.into_iter()
        .map(|mut values| {
            values.sort_by(f64::total_cmp);
            let Some(last) = values.len().checked_sub(1) else {
                return (f64::NAN, f64::NAN);
            };
            (
                values[last * 25 / 1000],
                values[(last * 975).div_ceil(1000)],
            )
        })
        .collect()
}

/// Picks a figure of a case: whether the case counts, and its value.
type Pick = fn(&CaseResult) -> (bool, bool);

/// The figures of (b): the name, the pick, and whether more is better.
const FIGURES: [(&str, Pick, bool); 5] = [
    ("useful@1 PFX", |c| (c.group == "PFX", c.useful1), true),
    (
        "useful@1 STRUCT",
        |c| (c.group == "STRUCT", c.useful1),
        true,
    ),
    ("useful@1 CLOSE", |c| (c.group == "CLOSE", c.useful1), true),
    (
        "falseClose@1 NOCLOSE",
        |c| (c.group == "NOCLOSE", c.false_close1),
        false,
    ),
    ("preselectWrong all", |c| (true, c.preselect_wrong), false),
];

/// The ratio of each figure of (b) over the test cases.
fn figures(base: &Score, model: &Score, units: &BTreeMap<&str, usize>) -> Vec<Ratio> {
    let mut ratios = Vec::new();
    for (name, pick, _) in FIGURES {
        let mut ratio = Ratio::new(name, units.len());
        for (a, b) in base.cases.iter().zip(&model.cases) {
            let (member, engine) = pick(a);
            if a.split != "test" || !member {
                continue;
            }
            let cells = &mut ratio.units[units[a.unit.as_str()]];
            cells[0] += f64::from(u8::from(engine));
            cells[1] += 1.0;
            cells[2] += f64::from(u8::from(pick(b).1));
            cells[3] += 1.0;
        }
        ratios.push(ratio);
    }
    ratios
}

/// Whether the base is the engine and the model was merged by it, in the
/// cases and in the simulation. The raw track dodges `preselectWrong` by never
/// preselecting.
fn product_track(base: &Score, model: &Score) -> bool {
    let of = |score: &Score, names: &[&str]| {
        let sim = score.sim.as_ref().map_or("", |sim| &sim.producer);
        [score.producer.as_str(), sim]
            .iter()
            .all(|producer| names.contains(producer))
    };
    of(base, &[ENGINE]) && of(model, &[ENGINE, ENGINE_EXTRA])
}

/// The line of (c).
fn invalid_line(invalid: Option<u64>) -> String {
    invalid.map_or_else(
        || "(c) invalid not checked (run the validity check first)\n".to_owned(),
        |invalid| format!("(c) invalid {invalid}\n"),
    )
}

/// The report and whether the model beats the engine.
fn verdict(base: &Score, model: &Score) -> Result<(String, bool), String> {
    let ids = |score: &Score| -> Vec<(String, String)> {
        let cases = score.cases.iter();
        cases.map(|c| (c.id.clone(), c.formula.clone())).collect()
    };
    let (Some(base_sim), Some(model_sim)) = (&base.sim, &model.sim) else {
        return Err("both score files need a simulation (`score --sim`)".to_owned());
    };
    let formulas = |sim: &Sim| -> Vec<(String, usize)> {
        let rows = sim.formulas.iter();
        rows.map(|f| (f.formula.clone(), f.chars)).collect()
    };
    if base.set != model.set || ids(base) != ids(model) || formulas(base_sim) != formulas(model_sim)
    {
        return Err("the two score files are not of one set".to_owned());
    }

    let test = |split: &str| split == "test";
    let units: BTreeSet<&str> = base
        .cases
        .iter()
        .filter(|c| test(&c.split))
        .map(|c| c.unit.as_str())
        .chain(
            base_sim
                .formulas
                .iter()
                .filter(|f| test(&f.split))
                .map(|f| f.unit.as_str()),
        )
        .collect();
    let units: BTreeMap<&str, usize> = units.into_iter().zip(0..).collect();
    let count = units.len();

    let mut ksr = Ratio::new("ksr", count);
    for (a, b) in base_sim.formulas.iter().zip(&model_sim.formulas) {
        if !test(&a.split) {
            continue;
        }
        let cells = &mut ksr.units[units[a.unit.as_str()]];
        #[allow(clippy::cast_precision_loss)] // Counts of a test set.
        {
            // ksr = (chars - keys) / chars.
            cells[0] += a.chars as f64 - a.keys as f64;
            cells[1] += a.chars as f64;
            cells[2] += b.chars as f64 - b.keys as f64;
            cells[3] += b.chars as f64;
        }
    }

    let mut ratios = vec![ksr];
    ratios.extend(figures(base, model, &units));

    let intervals = bootstrap(&ratios, count);
    let all: Vec<usize> = (0..count).collect();
    let mut report = format!(
        "test units {count}, {RESAMPLES} paired resamples, 95% intervals of model - engine\n"
    );
    let (low, high) = intervals[0];
    let gain = low > 0.0;
    let mut beats = gain;
    let _ = writeln!(
        report,
        "(a) ksr {:+.4} [{low:+.4}, {high:+.4}] {}",
        ratios[0].difference(&all).unwrap_or(f64::NAN),
        if gain { "above 0" } else { "not above 0" }
    );
    for ((ratio, &(low, high)), (_, _, more)) in
        ratios[1..].iter().zip(&intervals[1..]).zip(FIGURES)
    {
        let cases = ratio.count();
        #[allow(clippy::cast_precision_loss)]
        let judged = cases >= FEWEST as f64;
        // The upper bound of how much worse the model is.
        let worse = if more { -low } else { high };
        let holds = worse < MARGIN;
        beats &= holds || !judged;
        let state = match (judged, holds) {
            (false, _) => "left out: fewer than 30 test cases",
            (true, true) => "holds",
            (true, false) => "fails",
        };
        let _ = writeln!(
            report,
            "(b) {} n={cases} {:+.4} [{low:+.4}, {high:+.4}] {state}",
            ratio.name,
            ratio.difference(&all).unwrap_or(0.0),
        );
    }
    if !product_track(base, model) {
        beats = false;
        report.push_str(
            "not the product track: the base must be `engine` and the model `engine+extra`\n",
        );
    }
    beats &= model.invalid == Some(0);
    report.push_str(&invalid_line(model.invalid));
    report.push_str(if beats {
        "verdict: the model beats the engine\n"
    } else {
        "verdict: the model does not beat the engine\n"
    });
    Ok((report, beats))
}

fn read(path: &str) -> Result<Score, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    serde_json::from_str(&text).map_err(|_| format!("{path}: not a score file"))
}

/// The verdict of two score outputs given as values.
#[cfg(test)]
fn judge(base: &Value, model: &Value) -> Result<(String, bool), String> {
    let score =
        |value: &Value| serde_json::from_value::<Score>(value.clone()).map_err(|e| e.to_string());
    verdict(&score(base)?, &score(model)?)
}

/// `katex-eval compare BASE MODEL`.
pub fn command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    let [base, model] = args else {
        return Err("usage: katex-eval compare BASE.score.json MODEL.score.json".to_owned());
    };
    let (report, _) = verdict(&read(base)?, &read(model)?)?;
    output
        .write_all(report.as_bytes())
        .map_err(|_| "cannot write".to_owned())
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use serde_json::{Value, json};

    use super::judge;
    use crate::case::{Class, Formula, Gold, assign_units, read_formulas, tokens};
    use crate::cut::{cut, sim_points};
    use crate::run::{Producer, engine};
    use crate::score::{Predictions, Set, score};
    use crate::simulate::simulate;

    /// A row that offers `text` at the end of `prefix`.
    fn row(out: &mut String, id: &str, prefix: &str, text: &str) {
        let at = prefix.len();
        let row = json!({"id": id, "candidates": [{"start": at, "end": at, "text": text}]});
        let _ = writeln!(out, "{row}");
    }

    /// The command that comes next in `source` at `at`, if one does.
    fn command_at(source: &str, at: usize) -> Option<&str> {
        let next = tokens(&source[at..]).into_iter().next()?;
        (next.span.start == 0 && next.text.starts_with('\\') && next.text.len() > 2)
            .then_some(next.text)
    }

    /// The score of the engine, with `extra` merged in if given.
    fn scored(formulas: &[Formula], extra: Option<&Predictions>) -> Value {
        let result = cut(formulas);
        let engine = engine().unwrap();
        let producer = Producer::Engine(&engine, extra);
        let mut rows = Predictions::default();
        for input in &result.inputs {
            rows.add(&serde_json::to_string(&producer.predict(input)).unwrap());
        }
        let mut set = Set {
            formulas: formulas.to_vec(),
            cases: result.inputs.into_iter().zip(result.gold).collect(),
        };
        let mut value = score(&mut set, &rows).unwrap();
        value["sim"] = simulate(&mut set.formulas, producer, &mut Vec::new()).unwrap();
        value["invalid"] = json!(0);
        value
    }

    #[test]
    fn a_model_with_useful_commands_beats_the_engine_and_the_engine_does_not() {
        let file = include_str!("../../../fixtures/eval/seed/formulas.jsonl");
        let mut formulas = read_formulas(file.as_bytes()).unwrap();
        assign_units(&mut formulas);
        formulas.truncate(80);
        assign_units(&mut formulas);

        let mut planted = String::new();
        let result = cut(&formulas);
        let cmd = |gold: &&Gold| gold.class == Class::Cmd;
        for gold in result.gold.iter().filter(cmd) {
            let formula = formulas.iter().find(|f| f.id == gold.formula).unwrap();
            row(
                &mut planted,
                &gold.id,
                &formula.source[..gold.cursor],
                &gold.target,
            );
        }
        for point in sim_points(&formulas) {
            let source = &formulas[point.formula].source;
            if let Some(command) = command_at(source, point.cursor) {
                row(&mut planted, &point.input.id, &point.input.prefix, command);
            }
        }
        let planted = Predictions::read(planted.as_bytes()).unwrap();

        let base = scored(&formulas, None);
        let model = scored(&formulas, Some(&planted));
        let (report, beats) = judge(&base, &model).unwrap();
        assert!(beats, "{report}");
        assert!(report.ends_with("verdict: the model beats the engine\n"));
        assert_eq!(judge(&base, &model).unwrap().0, report);

        let (report, beats) = judge(&base, &base).unwrap();
        assert!(!beats, "{report}");
        assert!(report.contains("ksr +0.0000 [+0.0000, +0.0000] not above 0"));

        // Without the validity check, or with an invalid candidate, no win.
        for invalid in [Value::Null, json!(1)] {
            let mut unchecked = model.clone();
            unchecked["invalid"] = invalid;
            assert!(!judge(&base, &unchecked).unwrap().1);
        }
    }

    /// Forty units of one formula each, with a PFX case that the producer
    /// answers usefully or not.
    fn made(producer: &str, useful: bool, keys: usize) -> Value {
        let unit = |i: usize| format!("u{i:02}");
        let cases: Vec<Value> = (0..40)
            .map(|i| {
                json!({"id": unit(i), "formula": unit(i), "unit": unit(i),
                       "split": "test", "group": "PFX", "useful1": useful})
            })
            .collect();
        let formulas: Vec<Value> = (0..40)
            .map(|i| {
                json!({"formula": unit(i), "unit": unit(i), "split": "test",
                       "chars": 10, "keys": keys})
            })
            .collect();
        json!({"producer": producer, "cases": cases, "invalid": 0,
               "sim": {"producer": producer, "formulas": formulas}})
    }

    #[test]
    fn a_model_that_loses_a_figure_does_not_beat_the_engine() {
        let base = made("engine", true, 8);
        let (report, beats) = judge(&base, &made("engine+extra", true, 5)).unwrap();
        assert!(beats, "{report}");
        let (report, beats) = judge(&base, &made("engine+extra", false, 5)).unwrap();
        assert!(!beats, "{report}");
        assert!(report.contains("(a) ksr +0.3000 [+0.3000, +0.3000] above 0"));
        assert!(report.contains("useful@1 PFX n=40 -1.0000 [-1.0000, -1.0000] fails"));
    }

    #[test]
    fn only_the_product_track_against_the_engine_can_beat_it() {
        let engine = made("engine", true, 8);
        let better = made("engine+extra", true, 5);
        let mut raw_sim = better.clone();
        raw_sim["sim"]["producer"] = json!("file");
        for (base, model) in [
            (&engine, &made("file", true, 5)),
            (&engine, &raw_sim),
            (&made("file", true, 8), &better),
            (&made("engine+extra", true, 8), &better),
        ] {
            let (report, beats) = judge(base, model).unwrap();
            assert!(!beats, "{report}");
            assert!(report.contains("not the product track"), "{report}");
        }
    }
}
