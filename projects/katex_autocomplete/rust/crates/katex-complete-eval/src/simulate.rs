//! The typing simulation and `ksr` (`docs/rust-release-design.md`,
//! section 4.5).
//!
//! Each test formula is typed left to right. At every place where the user
//! would press a key, the producer is asked with the gold prefix. The user
//! accepts a candidate or `close` that is a structure hit with
//! `savedChars > 0`, at one key plus one per row down; its literal text is
//! then free. Each of its slots is typed as gold and left with one key (Tab)
//! where literal text follows.
//!
//! `--command-only` types the formulas a second time for `ksr.commandOnly`
//! (`rust/fixtures/eval/README.md`), where an accept gives a command name and
//! nothing else.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::case::{Formula, assign_units, hex, read_formulas, sha256, tokens};
use crate::cut::sim_points;
use crate::run::{Producer, engine, guard, latency, read_predictions, unused};
use crate::score::{
    HEADLINE, Prediction, check_manifest, rate, read_checked, saved_chars, scored, structure_hit,
};

/// What typing one formula cost.
#[derive(Debug, Default, PartialEq)]
pub struct Typed {
    /// Characters of the formula without whitespace.
    pub chars: usize,
    /// Keys pressed.
    pub keys: usize,
    /// Rows asked for that are malformed.
    pub malformed: usize,
}

/// What an accepted candidate gives: the cost of accepting it and the gold
/// ranges of its literal segments.
struct Accepted {
    keys: usize,
    free: Vec<Option<(usize, usize)>>,
}

/// Literal text that is there already, by where it starts and ends.
type Free = BTreeSet<(usize, usize)>;

/// The candidate that saves the most, of those that are a structure hit, save
/// a key and give the user text past `at` that is not there yet: an offer
/// taken once is not paid for again.
fn accept(source: &str, at: usize, row: &Prediction, have: &Free) -> Result<Option<Accepted>, ()> {
    let prefix = &source[..at];
    let (list, close) = scored(prefix, row).ok_or(())?;
    let gold = tokens(source);
    let ranked = list.into_iter().enumerate().map(|(i, c)| (i + 1, c));
    let mut best: Option<(i64, Accepted)> = None;
    for (rank, candidate) in ranked.chain(close.map(|c| (1, c))) {
        let saved = saved_chars(prefix, candidate, rank);
        if saved <= 0 || best.as_ref().is_some_and(|&(most, _)| most >= saved) {
            continue;
        }
        let Some(free) = structure_hit(&gold, prefix, candidate, 0) else {
            continue;
        };
        let new = |&(start, end): &(usize, usize)| {
            let start = start.max(at);
            end > at && !have.iter().any(|&(a, b)| a <= start && end <= b)
        };
        if free.iter().flatten().any(new) {
            best = Some((saved, Accepted { keys: rank, free }));
        }
    }
    Ok(best.map(|(_, accepted)| accepted))
}

/// Types a formula; `ask` gives the row at a cursor.
pub fn type_formula(source: &str, mut ask: impl FnMut(usize) -> Prediction) -> Typed {
    let mut typed = Typed {
        chars: source.chars().filter(|c| !c.is_whitespace()).count(),
        ..Typed::default()
    };
    let mut free = Free::new();
    // Where a slot ends, and Tab takes the cursor out of it.
    let mut tabs: BTreeSet<usize> = BTreeSet::new();
    let mut at = 0;
    while let Some(next) = source[at..].chars().next() {
        if let Some(&(_, end)) = free.iter().find(|&&(a, b)| a <= at && at < b) {
            typed.keys += usize::from(tabs.remove(&at));
            at = end;
            continue;
        }
        let accepted = accept(source, at, &ask(at), &free).unwrap_or_else(|()| {
            typed.malformed += 1;
            None
        });
        if let Some(accepted) = accepted {
            typed.keys += accepted.keys;
            let mut segments = accepted.free.into_iter();
            if let Some(Some((_, end))) = segments.next() {
                // The first segment holds the prefix: what it adds is free.
                if end > at {
                    free.insert((at, end));
                }
            }
            for (start, end) in segments.flatten() {
                free.insert((start, end));
                tabs.insert(start);
            }
            // A candidate that starts with a slot moves nothing: the user is
            // in the slot, and types on.
            if free.iter().any(|&(a, b)| a <= at && at < b) {
                continue;
            }
        }
        typed.keys += usize::from(!next.is_whitespace());
        at += next.len_utf8();
    }
    typed
}

/// The command name that accepting a row at `at` completes: where it ends and
/// the rank of the first candidate, or `close` at rank 1, that gives it.
fn accept_command(source: &str, at: usize, row: &Prediction) -> Result<Option<(usize, usize)>, ()> {
    let prefix = &source[..at];
    let (list, close) = scored(prefix, row).ok_or(())?;
    let gold = tokens(source);
    // The command that the cursor is before or inside of.
    let Some(end) = gold
        .iter()
        .find(|t| t.span.start as usize <= at && at < t.span.end as usize)
        .filter(|t| t.text.starts_with('\\'))
        .map(|t| t.span.end as usize)
    else {
        return Ok(None);
    };
    // Whitespace costs no key to type, so completing it saves none.
    let gain = source[at..end]
        .chars()
        .filter(|c| !c.is_whitespace())
        .count();
    let ranked = list.into_iter().enumerate().map(|(i, c)| (i + 1, c));
    Ok(close
        .map(|c| (1, c))
        .into_iter()
        .chain(ranked)
        .filter(|&(rank, _)| rank < gain)
        .find(|&(_, candidate)| {
            structure_hit(&gold, prefix, candidate, 0)
                .and_then(|matched| matched.first().copied().flatten())
                .is_some_and(|(_, reached)| reached >= end)
        })
        .map(|(rank, _)| (end, rank)))
}

/// Types a formula for `ksr.commandOnly`: an accept costs its rank and gives
/// the rest of one command name; every other visible character is typed.
pub fn type_commands(source: &str, mut ask: impl FnMut(usize) -> Prediction) -> Typed {
    let mut typed = Typed {
        chars: source.chars().filter(|c| !c.is_whitespace()).count(),
        ..Typed::default()
    };
    let mut at = 0;
    while let Some(next) = source[at..].chars().next() {
        let accepted = accept_command(source, at, &ask(at)).unwrap_or_else(|()| {
            typed.malformed += 1;
            None
        });
        if let Some((end, rank)) = accepted {
            typed.keys += rank;
            at = end;
        } else {
            typed.keys += usize::from(!next.is_whitespace());
            at += next.len_utf8();
        }
    }
    typed
}

/// `ksr.commandOnly` over the `test` formulas, all of them and the headline
/// strata (`null` where there are none).
fn command_only(formulas: &mut [Formula], producer: Producer<'_>) -> Result<Value, String> {
    assign_units(formulas);
    let points = sim_points(formulas);
    let places: HashMap<(usize, usize), usize> = points
        .iter()
        .enumerate()
        .map(|(index, point)| ((point.formula, point.cursor), index))
        .collect();
    // Characters and keys: all, then the headline.
    let mut sums = [(0, 0); 2];
    let mut malformed = 0;
    for (index, formula) in formulas.iter().enumerate() {
        if formula.split != "test" {
            continue;
        }
        let typed = guard(index + 1, || {
            type_commands(&formula.source, |at| {
                producer.predict(&points[places[&(index, at)]].input)
            })
        })?;
        malformed += typed.malformed;
        let headline = HEADLINE.contains(&formula.origin.as_str());
        for sum in sums.iter_mut().take(1 + usize::from(headline)) {
            sum.0 += typed.chars;
            sum.1 += typed.keys;
        }
    }
    let [all, headline] = sums.map(|(chars, keys): (usize, usize)| {
        #[allow(clippy::cast_precision_loss)] // Counts of a test set.
        let saved = chars as f64 - keys as f64;
        (chars > 0).then(|| json!({"chars": chars, "keys": keys, "ksr": rate(saved, chars)}))
    });
    let mut result = all.unwrap_or_else(|| json!({"chars": 0, "keys": 0, "ksr": null}));
    result["malformed"] = malformed.into();
    result["headline"] = headline.into();
    Ok(result)
}

/// Types every `test` formula. An unreadable or missing row predicts nothing.
pub fn simulate(
    formulas: &mut [Formula],
    producer: Producer<'_>,
    times: &mut Vec<Duration>,
) -> Result<Value, String> {
    assign_units(formulas);
    let points = sim_points(formulas);
    let places: HashMap<(usize, usize), usize> = points
        .iter()
        .enumerate()
        .map(|(index, point)| ((point.formula, point.cursor), index))
        .collect();
    let mut rows = Vec::new();
    let (mut chars, mut keys, mut malformed, mut unfit) = (0, 0, 0, 0);
    for (index, formula) in formulas.iter().enumerate() {
        if formula.split != "test" {
            continue;
        }
        let typed = guard(index + 1, || {
            type_formula(&formula.source, |at| {
                let input = &points[places[&(index, at)]].input;
                let start = Instant::now();
                let row = producer.predict(input);
                times.push(start.elapsed());
                unfit += producer.unfit(input);
                row
            })
        })?;
        chars += typed.chars;
        keys += typed.keys;
        malformed += typed.malformed;
        rows.push(json!({
            "formula": formula.id,
            "unit": formula.unit,
            "split": formula.split,
            "origin": formula.origin,
            "chars": typed.chars,
            "keys": typed.keys,
        }));
    }
    #[allow(clippy::cast_precision_loss)] // Counts of a test set.
    let saved = chars as f64 - keys as f64;
    Ok(json!({
        "schemaVersion": 1,
        "producer": producer.name(),
        "extraUnfit": unfit,
        "chars": chars,
        "keys": keys,
        "ksr": rate(saved, chars),
        "malformed": malformed,
        "formulas": rows,
    }))
}

const USAGE: &str = "usage: katex-eval simulate [--command-only] \
                     [--extra FILE | --predictions FILE] --formulas FILE --out FILE\n       \
                     katex-eval simulate [--command-only] [--extra FILE | --predictions FILE] \
                     --stdin";

/// `katex-eval simulate`.
pub fn command(
    args: &[String],
    input: impl BufRead,
    output: &mut impl Write,
    log: &mut impl Write,
) -> Result<(), String> {
    let (mut stdin, mut extra, mut file, mut path, mut out) = (false, None, None, None, None);
    let mut args = args.iter().map(String::as_str);
    let mut commands = false;
    while let Some(argument) = args.next() {
        match argument {
            "--stdin" => stdin = true,
            "--command-only" => commands = true,
            "--extra" => extra = args.next(),
            "--predictions" => file = args.next(),
            "--formulas" => path = args.next(),
            "--out" => out = args.next(),
            _ => return Err(USAGE.to_owned()),
        }
    }
    let files = path.is_some() || out.is_some();
    let complete = path.is_some() && out.is_some();
    if (extra.is_some() && file.is_some()) || (stdin && files) || (!stdin && !complete) {
        return Err(USAGE.to_owned());
    }
    let extra = extra.map(read_predictions).transpose()?;
    let file = file.map(read_predictions).transpose()?;
    let mut hashes = Map::new();
    let mut formulas = match path {
        Some(path) => {
            let text = read_checked(Path::new(path), &mut hashes)?;
            read_formulas(text.as_bytes())?
        }
        None => read_formulas(BufReader::new(input))?,
    };
    if let Some(path) = path {
        // The ids of an external producer are those of `cut --sim`.
        assign_units(&mut formulas);
        let mut text = String::new();
        for point in sim_points(&formulas) {
            text += &serde_json::to_string(&point.input)
                .map_err(|_| "a row cannot be written".to_owned())?;
            text.push('\n');
        }
        let digest = hex(sha256(text.as_bytes()));
        check_manifest(Path::new(path), "sim-inputs.jsonl", &digest)?;
        hashes.insert("sim-inputs.jsonl".to_owned(), digest.into());
    }
    let engine = engine()?;
    let producer = match &file {
        Some(file) => Producer::File(file),
        None => Producer::Engine(&engine, extra.as_ref()),
    };
    let mut times = Vec::new();
    let mut result = simulate(&mut formulas, producer, &mut times)?;
    if commands {
        result["commandOnly"] = command_only(&mut formulas, producer)?;
    }
    let written = |_: io::Error| "cannot write".to_owned();
    let mut summary = format!(
        "chars {}\nkeys {}\nksr {}\nmalformed {}\n{}",
        result["chars"],
        result["keys"],
        result["ksr"],
        result["malformed"],
        latency(times)
    );
    if commands {
        let only = &result["commandOnly"];
        let _ = writeln!(
            summary,
            "commandOnly keys {}\ncommandOnly ksr {}",
            only["keys"], only["ksr"]
        );
        let head = &only["headline"];
        if !head.is_null() {
            let _ = writeln!(
                summary,
                "commandOnly headline chars {} keys {} ksr {}",
                head["chars"], head["keys"], head["ksr"]
            );
        }
    }
    if let Some(extra) = &extra {
        let _ = writeln!(summary, "extra rows malformed {}", unused(extra));
        let _ = writeln!(
            summary,
            "extra candidates out of range {}",
            result["extraUnfit"]
        );
    }
    let Some(out) = out else {
        writeln!(output, "{result}").map_err(written)?;
        return log.write_all(summary.as_bytes()).map_err(written);
    };
    result["set"] = hashes.into();
    fs::write(out, format!("{result}\n")).map_err(|e| format!("cannot write {out}: {e}"))?;
    output.write_all(summary.as_bytes()).map_err(written)
}

#[cfg(test)]
mod tests {
    use super::{Typed, type_commands, type_formula};
    use crate::case::Input;
    use crate::run::{Producer, engine};
    use crate::score::{Candidate, Prediction, Predictions};

    fn typed(chars: usize, keys: usize) -> Typed {
        Typed {
            chars,
            keys,
            malformed: 0,
        }
    }

    fn offer(start: usize, end: usize, text: &str, stops: &[[usize; 2]]) -> Prediction {
        Prediction {
            candidates: vec![Candidate {
                start,
                end,
                text: text.to_owned(),
                stops: stops.to_vec(),
                ..Candidate::default()
            }],
            ..Prediction::default()
        }
    }

    #[test]
    fn nothing_offered_costs_every_visible_character() {
        let got = type_formula("a + é", |_| Prediction::default());
        assert_eq!(got, typed(3, 3));
    }

    #[test]
    fn literal_text_is_free_and_each_slot_is_left_with_one_key() {
        let source = "\\frac{1}{x} + 1";
        // At `\fr`: 3 keys typed, 1 to accept, `1`, Tab, `x`, Tab, `+`, `1`.
        let got = type_formula(source, |at| {
            if at == 3 {
                offer(0, 3, "\\frac{}{}", &[[6, 6], [8, 8]])
            } else {
                Prediction::default()
            }
        });
        assert_eq!(got, typed(13, 3 + 1 + 2 + 2 + 2));
    }

    #[test]
    fn a_row_down_costs_a_key_and_a_wrong_or_useless_offer_is_ignored() {
        let got = type_formula("\\alpha", |at| {
            if at != 2 {
                return Prediction::default();
            }
            let mut row = offer(0, 2, "\\aleph", &[]);
            row.candidates
                .extend(offer(0, 2, "\\alpha", &[]).candidates);
            row
        });
        assert_eq!(got, typed(6, 2 + 2));
        // One character saves nothing.
        let got = type_formula("ab", |at| {
            offer(at, at, if at == 0 { "a" } else { "b" }, &[])
        });
        assert_eq!(got, typed(2, 2));
        let got = type_formula("ab", |at| offer(at + 1, at, "x", &[]));
        assert_eq!(got.malformed, 2);
    }

    #[test]
    fn a_candidate_that_starts_with_a_slot_is_typed_into() {
        // One key to accept, `a`, `b`, then Tab past the `}\pi`.
        let got = type_formula("{ab}\\pi", |at| {
            if at == 1 {
                offer(1, 1, "xx}\\pi", &[[0, 2]])
            } else {
                Prediction::default()
            }
        });
        // `{`, accept, `a`, the offer is not made again, `b`, Tab.
        assert_eq!(got, typed(7, 5));
    }

    #[test]
    fn an_offer_taken_once_is_not_paid_for_again() {
        // The same text offered at every place inside the slot.
        let got = type_formula("{abc}\\pi", |at| {
            if (1..4).contains(&at) {
                offer(at, at, "xxx}\\pi", &[[0, 3]])
            } else {
                Prediction::default()
            }
        });
        // `{`, one accept, `a`, `b`, `c`, Tab.
        assert_eq!(got, typed(8, 6));
    }

    #[test]
    fn command_only_gives_the_name_and_no_brace_or_slot() {
        let source = "\\frac{1}{x}";
        // Offered at `\fr`, where `ksr` would also get both braces pairs.
        let got = type_commands(source, |at| {
            if at == 3 {
                offer(0, 3, "\\frac{}{}", &[[6, 6], [8, 8]])
            } else {
                Prediction::default()
            }
        });
        // `\fr`, accept, then `{1}{x}`.
        assert_eq!(got, typed(11, 3 + 1 + 6));
    }

    #[test]
    fn command_only_pays_the_rank_and_takes_nothing_without_a_gain() {
        let row = |at: usize| {
            let mut row = offer(0, at, "\\aleph", &[]);
            row.candidates
                .extend(offer(0, at, "\\alpha", &[]).candidates);
            row
        };
        let at_two = |at| {
            if at == 2 {
                row(at)
            } else {
                Prediction::default()
            }
        };
        assert_eq!(type_commands("\\alpha", at_two), typed(6, 2 + 2));
        // Two characters left at rank 2 save nothing.
        let at_four = |at| {
            if at == 4 {
                row(at)
            } else {
                Prediction::default()
            }
        };
        assert_eq!(type_commands("\\alpha", at_four), typed(6, 6));
        // Text that is no command is not taken, however long.
        let got = type_commands("abcd", |at| offer(at, at, &"abcd"[at..], &[]));
        assert_eq!(got, typed(4, 4));
    }

    #[test]
    fn command_only_counts_no_whitespace_after_a_name_as_saved() {
        // Two visible characters are left at `\alp`, none after the name.
        let got = type_commands("\\alpha   x", |at| {
            if at == 4 {
                let mut row = offer(0, at, "\\aleph", &[]);
                row.candidates
                    .extend(offer(0, at, "\\alpha", &[]).candidates);
                row
            } else if at == 6 {
                offer(0, at, "\\alpha", &[])
            } else {
                Prediction::default()
            }
        });
        assert_eq!(got, typed(7, 7));
    }

    #[test]
    fn command_only_takes_close_at_rank_one() {
        let got = type_commands("\\alpha", |at| {
            if at != 2 {
                return Prediction::default();
            }
            let mut row = offer(0, 2, "\\aleph", &[]);
            row.close = offer(0, 2, "\\alpha", &[]).candidates.pop();
            row
        });
        assert_eq!(got, typed(6, 2 + 1));
    }

    #[test]
    fn predictions_are_keyed_by_the_ids_of_the_prefixes() {
        let mut file = Predictions::default();
        file.add("{\"id\":\"s-000002\",\"candidates\":[{\"start\":1,\"end\":1,\"text\":\"bcd\"}]}");
        let ask = |id: &str| {
            Producer::File(&file).predict(&Input {
                id: id.to_owned(),
                prefix: "a".to_owned(),
                display: false,
                trigger: "automatic".to_owned(),
            })
        };
        assert_eq!(ask("s-000002").candidates.len(), 1);
        assert_eq!(ask("s-000001").candidates, []);
        let got = type_formula("abcd", |at| ask(&format!("s-{:06}", at + 1)));
        assert_eq!(got, typed(4, 2));
    }

    #[test]
    fn the_engine_saves_keys_on_a_command() {
        let engine = engine().unwrap();
        let source = "\\alpha + 1";
        let got = type_formula(source, |at| {
            Producer::Engine(&engine, None).predict(&Input {
                id: String::new(),
                prefix: source[..at].to_owned(),
                display: false,
                trigger: "automatic".to_owned(),
            })
        });
        assert!(got.keys < got.chars, "{got:?}");
    }
}
