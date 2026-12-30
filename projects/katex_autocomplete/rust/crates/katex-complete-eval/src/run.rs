//! The producers (`docs/rust-release-design.md`, section 4.6): the engine in
//! process, an external predictions file as it is, and the engine with that
//! file's candidates merged in as model proposals.

use std::cell::Cell;
use std::fmt::Write as _;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::panic::{self, AssertUnwindSafe};
use std::time::{Duration, Instant};

use katex_complete::{
    Candidate as Completion, CandidateKind, CandidateSource, CompletionRequest, Engine,
    EngineConfig, MathMode, Proposal, Span, TabStop, TriggerKind,
};

use crate::case::Input;
use crate::score::{Candidate, ENGINE, ENGINE_EXTRA, FILE, Prediction, Predictions, fits};

/// The confidence of a proposal that states none, less a little per rank so
/// that the producer's order is kept.
const CONFIDENCE: f32 = 0.5;

/// The engine of the default config.
pub fn engine() -> Result<Engine, String> {
    Engine::new(EngineConfig::default()).map_err(|_| "the engine cannot be built".to_owned())
}

pub fn mode(display: bool) -> MathMode {
    if display {
        MathMode::Display
    } else {
        MathMode::Inline
    }
}

/// Runs the work of row `row`; a panic names the row and nothing else.
pub fn guard<T>(row: usize, work: impl FnOnce() -> T) -> Result<T, String> {
    thread_local! {
        static QUIET: Cell<bool> = const { Cell::new(false) };
    }
    static HOOK: std::sync::Once = std::sync::Once::new();
    // The hook quotes what panicked, which may hold the input.
    HOOK.call_once(|| {
        let report = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if !QUIET.get() {
                report(info);
            }
        }));
    });
    QUIET.set(true);
    let result = panic::catch_unwind(AssertUnwindSafe(work));
    QUIET.set(false);
    result.map_err(|_| format!("panic at row {row}"))
}

/// Where predictions come from.
#[derive(Clone, Copy)]
pub enum Producer<'a> {
    /// The engine, with the candidates of a predictions file merged in.
    Engine(&'a Engine, Option<&'a Predictions>),
    /// A predictions file as it is (the raw track).
    File(&'a Predictions),
}

impl Producer<'_> {
    /// The name in the score and simulation files.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Engine(_, None) => ENGINE,
            Self::Engine(_, Some(_)) => ENGINE_EXTRA,
            Self::File(_) => FILE,
        }
    }

    /// The `--extra` candidates for an input whose edit or stops fall outside
    /// its prefix or text. The engine drops them without a word.
    pub fn unfit(&self, input: &Input) -> usize {
        let Self::Engine(_, Some(extra)) = self else {
            return 0;
        };
        let row = extra.rows.get(&input.id).and_then(Option::as_ref);
        let candidates = row.map_or(&[][..], |row| &row.candidates);
        let outside = |c: &&Candidate| !fits(&input.prefix, c);
        candidates.iter().filter(outside).count()
    }

    /// The row for an input. A file without one predicts nothing.
    pub fn predict(&self, input: &Input) -> Prediction {
        match *self {
            Self::Engine(engine, extra) => {
                let row = extra.and_then(|extra| extra.rows.get(&input.id)?.as_ref());
                let mut answer = complete(engine, input, row.map_or(&[], |row| &row.candidates));
                self.name().clone_into(&mut answer.producer);
                answer
            }
            Self::File(file) => file
                .rows
                .get(&input.id)
                .and_then(Clone::clone)
                .unwrap_or_else(|| Prediction {
                    id: input.id.clone(),
                    ..Prediction::default()
                }),
        }
    }
}

fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

fn proposal((rank, candidate): (usize, &Candidate)) -> Proposal {
    let stops = candidate.stops.iter().zip(1..=u8::MAX);
    let stops = stops
        .map(|(&[start, end], index)| {
            let span = Span {
                start: offset(start),
                end: offset(end),
            };
            TabStop::new(index, span)
        })
        .collect();
    let replace = Span {
        start: offset(candidate.start),
        end: offset(candidate.end),
    };
    let rank = f32::from(u16::try_from(rank).unwrap_or(u16::MAX));
    Proposal::new(replace, candidate.text.clone(), CandidateSource::Model)
        .with_tab_stops(stops)
        .with_kind(CandidateKind::Formula)
        .with_confidence(candidate.confidence.unwrap_or(CONFIDENCE - 1e-4 * rank))
}

fn wire(candidate: &Completion) -> Candidate {
    Candidate {
        start: candidate.edit.range.start as usize,
        end: candidate.edit.range.end as usize,
        text: candidate.edit.new_text.clone(),
        stops: candidate
            .tab_stops
            .iter()
            .map(|stop| [stop.range.start as usize, stop.range.end as usize])
            .collect(),
        // The serde name of the source.
        source: serde_json::to_value(candidate.source)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default(),
        confidence: None,
    }
}

/// The engine's answer. The grammar judges the extra candidates as it judges
/// any model's.
fn complete(engine: &Engine, input: &Input, extra: &[Candidate]) -> Prediction {
    let trigger = if input.trigger == "invoked" {
        TriggerKind::Invoked
    } else {
        TriggerKind::Automatic
    };
    let request = CompletionRequest::new(input.prefix.as_str(), input.prefix.len())
        .with_mode(mode(input.display))
        .with_trigger(trigger);
    let proposals = extra.iter().enumerate().map(proposal).collect();
    let mut row = Prediction {
        id: input.id.clone(),
        ..Prediction::default()
    };
    // The only error is a macro that does not compile, and there is none.
    if let Ok(response) = engine.complete_with(&request, proposals) {
        row.candidates = response.candidates.iter().map(wire).collect();
        row.close = response.close.as_ref().map(wire);
        row.preselect = response.preselect;
    }
    row
}

/// p50, p95, p99 and the maximum, for the terminal and never for a report.
pub fn latency(mut times: Vec<Duration>) -> String {
    times.sort_unstable();
    let Some(last) = times.len().checked_sub(1) else {
        return "latency: no request\n".to_owned();
    };
    let at = |percent: usize| times[(last * percent).div_ceil(100)].as_micros();
    format!(
        "latency us p50 {} p95 {} p99 {} max {}\n",
        at(50),
        at(95),
        at(99),
        at(100)
    )
}

/// Reads an `--extra` or `--predictions` file.
pub fn read_predictions(path: &str) -> Result<Predictions, String> {
    let file = fs::File::open(path).map_err(|e| format!("cannot open {path}: {e}"))?;
    Predictions::read(BufReader::new(file))
}

/// The rows of a predictions file that `--extra` cannot use.
pub fn unused(extra: &Predictions) -> usize {
    extra.stray + extra.rows.values().filter(|row| row.is_none()).count()
}

const USAGE: &str = "usage: katex-eval run --producer engine [--extra FILE] \
                     --inputs FILE --out FILE\n       \
                     katex-eval run --producer engine [--extra FILE] --stdin";

/// `katex-eval run`.
pub fn command(
    args: &[String],
    input: impl BufRead,
    output: &mut impl Write,
    log: &mut impl Write,
) -> Result<(), String> {
    let (mut stdin, mut producer, mut extra, mut inputs, mut out) = (false, None, None, None, None);
    let mut args = args.iter().map(String::as_str);
    while let Some(argument) = args.next() {
        match argument {
            "--stdin" => stdin = true,
            "--producer" => producer = args.next(),
            "--extra" => extra = args.next(),
            "--inputs" => inputs = args.next(),
            "--out" => out = args.next(),
            _ => return Err(USAGE.to_owned()),
        }
    }
    let files = inputs.is_some() || out.is_some();
    let complete = inputs.is_some() && out.is_some();
    if producer != Some("engine") || (stdin && files) || (!stdin && !complete) {
        return Err(USAGE.to_owned());
    }
    let extra = extra.map(read_predictions).transpose()?;
    let text = match inputs {
        Some(path) => fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?,
        None => io::read_to_string(input).map_err(|_| "cannot read stdin".to_owned())?,
    };
    let engine = engine()?;
    let producer = Producer::Engine(&engine, extra.as_ref());
    let mut rows = String::new();
    let mut times = Vec::new();
    let mut unfit = 0;
    for (index, line) in text.lines().enumerate() {
        let row = index + 1;
        if line.trim().is_empty() {
            continue;
        }
        let input: Input =
            serde_json::from_str(line).map_err(|_| format!("line {row}: not an input row"))?;
        let start = Instant::now();
        let prediction = guard(row, || producer.predict(&input))?;
        times.push(start.elapsed());
        unfit += producer.unfit(&input);
        rows += &serde_json::to_string(&prediction)
            .map_err(|_| "a row cannot be written".to_owned())?;
        rows.push('\n');
    }
    let written = |_: io::Error| "cannot write".to_owned();
    let mut summary = format!("rows {}\n{}", times.len(), latency(times));
    if let Some(extra) = &extra {
        let _ = writeln!(summary, "extra rows malformed {}", unused(extra));
        let _ = writeln!(summary, "extra candidates out of range {unfit}");
    }
    let Some(out) = out else {
        output.write_all(rows.as_bytes()).map_err(written)?;
        return log.write_all(summary.as_bytes()).map_err(written);
    };
    fs::write(out, rows).map_err(|e| format!("cannot write {out}: {e}"))?;
    output.write_all(summary.as_bytes()).map_err(written)
}

#[cfg(test)]
mod tests {
    use super::{Producer, engine, guard};
    use crate::case::Input;
    use crate::score::Predictions;

    fn input(prefix: &str) -> Input {
        Input {
            id: "c".to_owned(),
            prefix: prefix.to_owned(),
            display: false,
            trigger: "automatic".to_owned(),
        }
    }

    #[test]
    fn extra_candidates_pass_through_the_grammar() {
        let mut extra = Predictions::default();
        // A `}` closes nothing here; `\pi` is fine; the third does not start
        // at what is typed, which a model's text must do.
        extra.add(
            "{\"id\":\"c\",\"candidates\":[\
             {\"start\":4,\"end\":4,\"text\":\"}\"},\
             {\"start\":4,\"end\":4,\"text\":\"\\\\pi\"},\
             {\"start\":2,\"end\":4,\"text\":\"b\"}]}",
        );
        let engine = engine().unwrap();
        let row = Producer::Engine(&engine, Some(&extra)).predict(&input("a + "));
        let got: Vec<(&str, &str)> = row
            .candidates
            .iter()
            .map(|c| (c.text.as_str(), c.source.as_str()))
            .collect();
        assert_eq!(got, [("\\pi", "model")]);
        let alone = Producer::Engine(&engine, None).predict(&input("a + "));
        assert_eq!(alone.candidates, []);
        // The raw track takes the file as it is.
        let raw = Producer::File(&extra).predict(&input("a + "));
        assert_eq!(raw.candidates.len(), 3);
        assert_eq!(
            (alone.producer.as_str(), row.producer.as_str()),
            ("engine", "engine+extra")
        );
        assert_eq!(raw.producer, "");
    }

    #[test]
    fn extra_candidates_out_of_range_are_counted() {
        let mut extra = Predictions::default();
        extra.add(
            "{\"id\":\"c\",\"candidates\":[\
             {\"start\":9,\"end\":9,\"text\":\"b\"},\
             {\"start\":4,\"end\":4,\"text\":\"b\",\"stops\":[[0,5]]},\
             {\"start\":4,\"end\":4,\"text\":\"b\"}]}",
        );
        let engine = engine().unwrap();
        let producer = Producer::Engine(&engine, Some(&extra));
        assert_eq!(producer.unfit(&input("a + ")), 2);
        assert_eq!(Producer::File(&extra).unfit(&input("a + ")), 0);
    }

    #[test]
    fn a_panic_names_its_row_and_quotes_nothing() {
        let error = guard(7, || panic!("CANARY")).map(|(): ()| ());
        assert_eq!(error.unwrap_err(), "panic at row 7");
    }
}
