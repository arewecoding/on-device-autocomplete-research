//! Matching, tail modes, cutting, checks and ordering (design 6).

use std::cmp::Ordering;

use katex_complete::{
    CandidateKind, CandidateSource, CompletionContext, ContextKind, MathMode, PositionEncoding,
    Proposal, Span, Terminal, TriggerKind, next_token,
};

use crate::Memory;
use crate::key::{Closer, Keyed, SEPARATOR, evidence};
use crate::store::Record;

/// The most index entries one range scan reads.
const MAX_SCAN: usize = 4096;
/// The most records that are tried.
const MAX_PROBES: usize = 16;
/// The most bytes of results that one request checks.
const MAX_CHECKED_BYTES: usize = 8_000;
/// The least evidence before the replaced range for `Automatic`.
const MIN_EVIDENCE: usize = 4;
/// The least number of tokens that a proposal adds.
const MIN_ADDED: usize = 2;
/// The most characters of a label.
const LABEL_CHARS: usize = 80;
/// White space as `KaTeX` counts it.
const SPACE: [char; 4] = [' ', '\t', '\r', '\n'];

/// What follows the replaced range (design 6.4).
enum Tail {
    /// Only white space.
    End,
    /// Only closers and empty groups, which the edit replaces; `closers` are
    /// those outside the empty groups, which the record must have.
    Fill { closers: String },
    /// Tokens that must end the record; `key` is theirs.
    Suffix {
        key: String,
        tokens: usize,
        spaced: bool,
    },
}

/// What is the same for every record of one request. It holds formula text,
/// so it has no `Debug`.
struct Request<'c, 'a> {
    context: &'c CompletionContext<'a>,
    /// How many tokens stand before the replaced range.
    before: usize,
    /// The least tokens the matched prefix has: `before`, and the partial one.
    matched: usize,
    /// The source from the replaced range to the cursor.
    typed: &'a str,
    /// Tokens of the source, spaces left out.
    source_tokens: usize,
    tail: Tail,
}

impl Memory {
    /// What [`MemoryProvider`](crate::MemoryProvider) proposes, for hosts
    /// that call providers themselves (`Engine::context`, then
    /// `complete_with`).
    pub fn proposals(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>) {
        // `None` is "memory stays out".
        let _ = self.recall(context, out);
    }

    fn recall(&self, context: &CompletionContext<'_>, out: &mut Vec<Proposal>) -> Option<()> {
        let source = context.source;
        let start = context.replace.start as usize;
        let invoked = context.trigger == TriggerKind::Invoked;
        if self.is_empty() || context.selection.start != context.selection.end {
            return None;
        }
        let typed = source.get(start..context.cursor)?;
        let partial = match context.kind {
            ContextKind::Other | ContextKind::Script { .. } => "",
            // A word is being typed: only when asked.
            ContextKind::Command { .. } if invoked => typed,
            _ => return None,
        };
        let head = self.key_grammar().lex(source.get(..start)?);
        if !invoked && evidence(&head.tokens) < MIN_EVIDENCE {
            return None;
        }
        let before = head.tokens.len();

        let prefix = format!("{}{partial}", head.key);
        // With nothing to match, the records come from the order index, which
        // has the best first; otherwise from one range scan of the keys.
        let ordered = (before == 0 && partial.is_empty()).then(|| self.in_order());
        let keyed = ordered.is_none().then(|| self.with_key_prefix(&prefix));
        let mut scan = ordered
            .into_iter()
            .flatten()
            .chain(keyed.into_iter().flatten())
            .take(MAX_SCAN)
            .peekable();
        scan.peek()?;

        // Typing at the end, the usual case, the head is the whole source.
        let lexed;
        let whole = if start == source.len() {
            &head
        } else {
            lexed = self.key_grammar().lex(source);
            &lexed
        };
        let request = Request {
            context,
            before,
            matched: before + usize::from(!partial.is_empty()),
            typed,
            source_tokens: words(&whole.key),
            tail: tail(source, context.replace.end as usize, whole)?,
        };
        let found = best(scan.filter(|record| request.fits(record)), |record| {
            request.keeps_closers(record)
        });

        let limit = if invoked { 3 } else { 1 };
        let mut checked = 0;
        // The keys that have a proposal: one spelling of each.
        let mut taken: Vec<&str> = Vec::new();
        for record in found {
            if taken.len() == limit {
                break;
            }
            if taken.contains(&&*record.key) {
                continue;
            }
            let Some((replace, new_text, result)) = request.cut(record) else {
                continue;
            };
            // The engine drops such a proposal: it may not take a slot.
            if has_blocked_command(&new_text) {
                continue;
            }
            checked += result.len();
            if checked > MAX_CHECKED_BYTES {
                break;
            }
            if self.key_grammar().lex(&result).key != *record.key
                || !context
                    .grammar
                    .check(&result, PositionEncoding::Utf8)
                    .is_valid()
            {
                continue;
            }
            let confidence = confidence(
                record.origins.len(),
                record.accepted,
                context.replace.start != context.replace.end,
                taken.len(),
            );
            out.push(
                Proposal::new(replace, new_text, CandidateSource::Memory)
                    .with_kind(CandidateKind::Formula)
                    .with_confidence(confidence)
                    .with_label(label(&record.text))
                    .with_detail("from your notes")
                    .with_data(self.id(record).to_data()),
            );
            taken.push(&record.key);
        }
        Some(())
    }
}

impl Request<'_, '_> {
    /// Whether `record` has something to add here and ends as the tail asks.
    fn fits(&self, record: &Record) -> bool {
        let count = record.token_starts.len();
        if count <= self.before {
            return false;
        }
        match &self.tail {
            Tail::End | Tail::Fill { .. } => true,
            Tail::Suffix { key, tokens, .. } => {
                self.matched + tokens <= count
                    && record
                        .key
                        .strip_suffix(key.as_str())
                        .is_some_and(|rest| rest.is_empty() || rest.ends_with(SEPARATOR))
            }
        }
    }

    /// Whether `record` has every closer that a fill edit would delete. It
    /// reads the record's closers, so [`best`] asks only for records that
    /// could be tried.
    fn keeps_closers(&self, record: &Record) -> bool {
        match &self.tail {
            Tail::Fill { closers } => covers(
                &record.closers,
                &record.token_starts,
                &record.text,
                self.before,
                closers,
            ),
            _ => true,
        }
    }

    /// The range to replace, its new text and the formula that results, or
    /// `None` if `record` may not be offered (design 6.5).
    fn cut(&self, record: &Record) -> Option<(Span, String, String)> {
        let context = self.context;
        let source = context.source;
        let text = &*record.text;
        if context.mode == MathMode::Inline && breaks_inline(text) {
            return None;
        }
        if words(&record.key) < self.source_tokens + MIN_ADDED {
            return None;
        }
        let from = *record.token_starts.get(self.before)? as usize;
        let mut replace = context.replace;
        let to = match &self.tail {
            Tail::End => text.len(),
            Tail::Fill { .. } => {
                replace.end = u32::try_from(source.len()).ok()?;
                text.len()
            }
            Tail::Suffix { tokens, .. } => {
                let first = record.token_starts.len().checked_sub(*tokens)?;
                *record.token_starts.get(first)? as usize
            }
        };
        let mut piece = text.get(from..to)?;
        if matches!(self.tail, Tail::Suffix { spaced: true, .. }) {
            piece = without_trailing_space(piece);
        }
        let mut new_text = String::new();
        let cursor_side = source.get(..context.cursor)?;
        if context.replace.start == context.replace.end && !cursor_side.ends_with(SPACE) {
            let head = text.get(..from)?;
            new_text.push_str(head.get(head.trim_end_matches(SPACE).len()..)?);
        }
        new_text.push_str(piece);
        if !new_text.starts_with(self.typed) {
            return None;
        }
        let result = [
            source.get(..replace.start as usize)?,
            &new_text,
            source.get(replace.end as usize..)?,
        ]
        .concat();
        Some((replace, new_text, result))
    }
}

/// Whether `text` has a command that the engine refuses in a proposal.
///
/// Lexing without literal mode is enough. `text` starts where a context's range
/// does, which is never inside a literal argument, and in a record the commands
/// whose arguments read `%` as a character are all blocked: the first of them
/// is seen before any such `%`.
fn has_blocked_command(text: &str) -> bool {
    let mut at = 0;
    while let Some(token) = next_token(text, at, false) {
        if matches!(token.terminal(), Terminal::Command(id) if id.command().blocked.is_some()) {
            return true;
        }
        at = token.span.end as usize;
    }
    false
}

/// The tail of `source` from `end`; `whole` is the source lexed. `None` if it
/// is in none of the modes.
fn tail(source: &str, end: usize, whole: &Keyed) -> Option<Tail> {
    let rest = source.get(end..)?;
    if rest.trim_start_matches(SPACE).is_empty() {
        return Some(Tail::End);
    }
    if let Some(closers) = closers_of(rest) {
        return Some(Tail::Fill { closers });
    }
    let first = whole
        .tokens
        .partition_point(|token| (token.start as usize) < end);
    let tokens = whole.tokens.len() - first;
    if tokens == 0 {
        return None;
    }
    let cut = match first.checked_sub(1) {
        Some(last) => whole.tokens.get(last)?.key_end as usize,
        None => 0,
    };
    Some(Tail::Suffix {
        key: whole.key.get(cut..)?.to_owned(),
        tokens,
        spaced: rest.starts_with(SPACE),
    })
}

/// The `}`, `]` and `)` of `rest` that are outside empty groups, if `rest` is
/// only those, empty `{}` and `[]` groups, `^{}`, `_{}` and white space.
fn closers_of(rest: &str) -> Option<String> {
    let mut chars = rest.chars().filter(|c| !SPACE.contains(c));
    let mut closers = String::new();
    while let Some(c) = chars.next() {
        let ok = match c {
            '}' | ']' | ')' => {
                closers.push(c);
                true
            }
            '{' => chars.next() == Some('}'),
            '[' => chars.next() == Some(']'),
            '^' | '_' => chars.next() == Some('{') && chars.next() == Some('}'),
            _ => false,
        };
        if !ok {
            return None;
        }
    }
    Some(closers)
}

/// Whether a record has `wanted`, in this order, among its closers that close
/// something in its first `typed` tokens, which are what is typed. It reads
/// them from the last one, which is where they mostly are.
fn covers(
    closers: &[Closer],
    token_starts: &[u32],
    text: &str,
    typed: usize,
    wanted: &str,
) -> bool {
    let mut wanted = wanted.bytes().rev();
    let Some(mut next) = wanted.next() else {
        return true;
    };
    let rest = closers.iter().rev();
    for closer in rest.take_while(|closer| closer.at as usize >= typed) {
        if closer.after as usize > typed {
            continue;
        }
        let byte = token_starts
            .get(closer.at as usize)
            .and_then(|&start| text.as_bytes().get(start as usize));
        if byte == Some(&next) {
            let Some(c) = wanted.next() else {
                return true;
            };
            next = c;
        }
    }
    false
}

/// `piece` without the white space at its end, which stays if it belongs to a
/// control space.
fn without_trailing_space(piece: &str) -> &str {
    let trimmed = piece.trim_end_matches(SPACE);
    let backslashes = trimmed.len() - trimmed.trim_end_matches('\\').len();
    if backslashes % 2 == 0 { trimmed } else { piece }
}

/// Whether `text` would break the host's inline math: a newline, a backtick or
/// a `$` that no backslash escapes.
fn breaks_inline(text: &str) -> bool {
    let mut escaped = false;
    for c in text.chars() {
        match c {
            '\n' | '\r' | '`' => return true,
            '$' if !escaped => return true,
            _ => {}
        }
        escaped = c == '\\' && !escaped;
    }
    false
}

/// The number of tokens of a key that are not spaces.
fn words(key: &str) -> usize {
    key.split_terminator(SEPARATOR)
        .filter(|token| *token != " ")
        .count()
}

/// The best [`MAX_PROBES`] of the `records` that `keep` takes, best first. It
/// holds only a few of them at a time, and does not ask `keep` about a record
/// that cannot be among the best.
fn best<'a>(
    records: impl Iterator<Item = &'a Record>,
    keep: impl Fn(&Record) -> bool,
) -> Vec<&'a Record> {
    /// Cut back only when this full, so that a cut pays for many records.
    const ROOM: usize = 4 * MAX_PROBES;
    fn cut(held: &mut Vec<&Record>) {
        if held.len() > MAX_PROBES {
            held.select_nth_unstable_by(MAX_PROBES - 1, |a, b| best_first(a, b));
            held.truncate(MAX_PROBES);
        }
    }
    let mut held = Vec::with_capacity(ROOM);
    // The last of the best at the latest cut.
    let mut worst: Option<&Record> = None;
    // `for_each` lets a chained iterator run as two plain loops.
    records.for_each(|record| {
        if worst.is_some_and(|worst| best_first(record, worst) != Ordering::Less) || !keep(record) {
            return;
        }
        if held.len() == ROOM {
            cut(&mut held);
            worst = held.get(MAX_PROBES - 1).copied();
        }
        held.push(record);
    });
    cut(&mut held);
    held.sort_unstable_by(|a, b| best_first(a, b));
    held
}

/// Origins, accepts and recency, each descending, then shorter, then bytes.
fn best_first(a: &Record, b: &Record) -> Ordering {
    (b.origins.len(), b.accepted, b.tick)
        .cmp(&(a.origins.len(), a.accepted, a.tick))
        .then_with(|| a.text.len().cmp(&b.text.len()))
        .then_with(|| a.text.cmp(&b.text))
}

/// The confidence of design 6.7; `rank` is the place among memory's proposals.
fn confidence(origins: usize, accepted: u32, replaces: bool, rank: usize) -> f32 {
    let small = |n: usize| f32::from(u8::try_from(n).unwrap_or(u8::MAX));
    let mut confidence = 0.45
        + 0.05 * small(origins.saturating_sub(1).min(3))
        + 0.05 * small(accepted.min(2) as usize);
    if replaces {
        confidence = confidence.min(0.35);
    }
    confidence - 0.0125 * small(rank)
}

/// The whole formula on one line, cut at [`LABEL_CHARS`].
fn label(text: &str) -> String {
    text.replace("\r\n", " ")
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .take(LABEL_CHARS)
        .collect()
}

#[cfg(test)]
mod tests {
    use katex_complete::{CompletionRequest, Engine, EngineConfig, Proposal, TriggerKind};

    use super::{
        breaks_inline, closers_of, confidence, covers, label, without_trailing_space, words,
    };
    use crate::key::{KeyGrammar, closers};
    use crate::{Memory, MemoryConfig};

    /// What a memory of `formulas`, one origin each and in this order,
    /// proposes at `‸`.
    fn propose(formulas: &[&str], input: &str, trigger: TriggerKind) -> Vec<Proposal> {
        let mut memory = Memory::new(MemoryConfig::default());
        for (i, formula) in formulas.iter().enumerate() {
            assert_eq!(memory.set_origin(&i.to_string(), [*formula]).added, 1);
        }
        ask(&memory, input, trigger)
    }

    /// What `memory` proposes at `‸`.
    fn ask(memory: &Memory, input: &str, trigger: TriggerKind) -> Vec<Proposal> {
        let cursor = input.find('\u{2038}').unwrap_or(input.len());
        let source = input.replace('\u{2038}', "");
        let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
        let request = CompletionRequest::new(source, cursor).with_trigger(trigger);
        let context = engine
            .context(&request)
            .unwrap_or_else(|e| panic!("{e}"))
            .unwrap_or_else(|| panic!("no context"));
        let mut out = Vec::new();
        memory.proposals(&context.view(), &mut out);
        out
    }

    fn texts(proposals: &[Proposal]) -> Vec<&str> {
        proposals.iter().map(|p| p.new_text.as_str()).collect()
    }

    const AUTO: TriggerKind = TriggerKind::Automatic;
    const ASKED: TriggerKind = TriggerKind::Invoked;

    #[test]
    fn closers_and_empty_groups_are_fill() {
        for rest in ["}", "]", ")", "}{}", "}^{}", "_{ }", " ] [] ", "}})", "]{}"] {
            assert!(closers_of(rest).is_some(), "{rest:?}");
        }
        for rest in ["{", "^", "^2", "{x}", "\\}", "}+", "{{}}", "[)"] {
            assert!(closers_of(rest).is_none(), "{rest:?}");
        }
        assert_eq!(closers_of("}^{} [] ) ]").as_deref(), Some("})]"));
    }

    /// Whether `record` covers `wanted` when its first `typed` tokens are
    /// typed.
    fn covered(record: &str, typed: usize, wanted: &str) -> bool {
        let keyed = KeyGrammar::new().lex(record);
        let starts: Vec<u32> = keyed.tokens.iter().map(|t| t.start).collect();
        covers(&closers(&keyed.key), &starts, record, typed, wanted)
    }

    #[test]
    fn closers_are_covered_by_those_that_close_what_is_typed() {
        // `(x` is typed: two tokens.
        assert!(covered("(x)+1", 2, ")"));
        assert!(!covered("(x)+1", 2, "))"));
        // The `)` of `(y)` closes its own `(`.
        assert!(!covered("(x)+(y)", 2, "))"));
        assert!(!covered("(x+(y)", 2, "))"));
        assert!(covered("{(x)}", 3, ")}"));
        assert!(!covered("{(x)}", 3, "})"));
        // `\\}` is not a closer.
        assert!(!covered("{x\\}", 2, "}"));
        // Half-open intervals, typed and in the rest.
        assert!(covered("[0,1)", 4, ")"));
        assert!(covered("(x+(0,1])", 2, ")"));
        // Not the user's: in a group or a `\\right` that comes later.
        assert!(!covered("(x\\text{)}", 2, ")"));
        assert!(!covered("(x+\\left[a\\right)", 2, ")"));
        // The `\\right` of a typed `\\left` closes what is typed.
        assert!(covered("\\left(x\\right)", 3, ")"));
        assert!(!covered("(x+\\left|a\\right)", 2, ")"));
        // A `(` in a later group does not take the user's closer.
        assert!(covered("(x\\text{ (})", 2, ")"));
        // Typed inside the group, the closer in it is the user's.
        assert!(covered("\\text{(x)}", 4, ")}"));
        assert!(covered("x", 1, ""));
    }

    #[test]
    fn fill_keeps_the_closers_that_the_record_lacks() {
        let record = ["\\sigma(x) = \\frac{1}{1+e^{-x}}"];
        let out = propose(&record, "\\sigma(x\u{2038})", ASKED);
        assert_eq!(texts(&out), [") = \\frac{1}{1+e^{-x}}"]);
        for input in [
            "\\sigma(x\u{2038}))",
            "\\sigma(x\u{2038})]",
            "\\sigma(x\u{2038})}",
        ] {
            assert!(propose(&record, input, ASKED).is_empty(), "{input}");
        }
        // With an outer `(` typed, both `)` are the record's.
        let out = propose(&["f(\\sigma(x)) + 1"], "f(\\sigma(x\u{2038}))", ASKED);
        assert_eq!(texts(&out), [")) + 1"]);
        // A `)` in text or after `\\right` is not the user's; `]` of an
        // interval does not use up the `)` after it.
        for record in ["f(x\\text{)} + 1 + y", "f(x+\\left[a\\right) + 1"] {
            assert!(
                propose(&[record], "f(x\u{2038})", ASKED).is_empty(),
                "{record}"
            );
        }
        let out = propose(&["\\mu(x \\cap (0, 1]) = 1"], "\\mu(x\u{2038})", ASKED);
        assert_eq!(texts(&out), [" \\cap (0, 1]) = 1"]);
    }

    #[test]
    fn a_record_that_lacks_a_closer_takes_no_probe() {
        // 16 newer records have one `)`; the oldest has two.
        let mut formulas = vec!["x+y+(z+(a)) + 1".to_owned()];
        formulas.extend((0..16).map(|i| format!("x+y+(z+(a) + {i}")));
        let mut memory = Memory::new(MemoryConfig::default());
        for (i, formula) in formulas.iter().enumerate() {
            memory.set_origin(&i.to_string(), [formula.as_str()]);
        }
        assert_eq!(memory.len(), 17);
        let out = ask(&memory, "x+y+(z+(a\u{2038}))", ASKED);
        assert_eq!(texts(&out), [")) + 1"]);
    }

    #[test]
    fn what_breaks_inline_math() {
        for text in ["a\nb", "a\rb", "a`b", "\\text{$x$}", "a\\\\$"] {
            assert!(breaks_inline(text), "{text:?}");
        }
        assert!(!breaks_inline("\\$5 + \\\\\\$6"));
    }

    #[test]
    fn a_control_space_keeps_its_space() {
        assert_eq!(without_trailing_space("2\\alpha "), "2\\alpha");
        assert_eq!(without_trailing_space("a\\ "), "a\\ ");
        assert_eq!(without_trailing_space("a\\\\ "), "a\\\\");
    }

    #[test]
    fn spaces_are_not_words() {
        assert_eq!(words("a\u{1f} \u{1f}\\ \u{1f}"), 2);
    }

    #[test]
    fn confidence_and_its_steps() {
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-6, "{a} {b}");
        near(confidence(1, 0, false, 0), 0.45);
        near(confidence(3, 2, false, 0), 0.65);
        near(confidence(9, 9, false, 0), 0.70);
        near(confidence(1, 0, false, 2), 0.425);
        near(confidence(3, 2, true, 0), 0.35);
        near(confidence(3, 2, true, 1), 0.3375);
    }

    #[test]
    fn a_label_is_one_short_line() {
        assert_eq!(label("a\r\nb\nc"), "a b c");
        let long = "\u{e9}".repeat(100);
        assert_eq!(label(&long).chars().count(), 80);
    }

    #[test]
    fn three_when_asked_and_one_when_not() {
        // Newest first, and every confidence a step below the one before.
        let out = propose(
            &["x+y+z+a+1", "x+y+z+b+2", "x+y+z+c+3", "x+y+z+d+4"],
            "x+y+z+\u{2038}",
            ASKED,
        );
        assert_eq!(texts(&out), ["d+4", "c+3", "b+2"]);
        assert!(out.windows(2).all(|w| w[0].confidence > w[1].confidence));
        let out = propose(&["x+y+z+a+1", "x+y+z+b+2"], "x+y+z+\u{2038}", AUTO);
        assert_eq!(texts(&out), ["b+2"]);
    }

    #[test]
    fn a_blocked_command_takes_no_slot() {
        // The refused one is in two origins, so it ranks first.
        let blocked = "x + y + \\href{a}{b}";
        let mut memory = Memory::new(MemoryConfig::default());
        memory.set_origin("1", ["x + y + z + w", blocked]);
        memory.set_origin("2", [blocked]);
        assert_eq!(memory.len(), 2);
        let out = ask(&memory, "x + y + \u{2038}", AUTO);
        assert_eq!(texts(&out), ["z + w"]);
    }

    #[test]
    fn a_literal_percent_needs_no_literal_lexing() {
        // `%` is a comment in the argument of `\message`: never kept.
        let commented = "x + y + \\message{50%} \\href{a}{b}";
        let mut memory = Memory::new(MemoryConfig::default());
        let report = memory.set_origin("1", ["x + y + z + w", commented]);
        assert_eq!((report.added, report.comment), (1, 1));
        assert_eq!(texts(&ask(&memory, "x + y + \u{2038}", AUTO)), ["z + w"]);
        // It is a character in a URL, but no range can start in one.
        let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
        for source in ["x + y + \\url{50", "x + y + \\url "] {
            let request = CompletionRequest::new(source, source.len()).with_trigger(ASKED);
            let context = engine.context(&request).unwrap_or_else(|e| panic!("{e}"));
            assert!(context.is_none(), "{source:?}");
        }
    }

    #[test]
    fn a_control_space_before_a_suffix_is_kept() {
        let out = propose(&["a+b+c\\ d+e"], "a+b+\u{2038} d+e", ASKED);
        assert_eq!(texts(&out), ["c\\ "]);
    }

    #[test]
    fn a_suffix_ends_on_a_token_boundary() {
        // `lpha` ends the last token but is no token.
        assert_eq!(
            texts(&propose(&["a+b+c+\\alpha"], "a+b+\u{2038}lpha", ASKED)).len(),
            0
        );
    }

    #[test]
    fn the_best_of_many_records_are_probed() {
        // Enough for the scan to cut its buffer several times.
        let formulas: Vec<String> = (100..300).map(|i| format!("x+y+z+a+{i}")).collect();
        let formulas: Vec<&str> = formulas.iter().map(String::as_str).collect();
        let out = propose(&formulas, "x+y+z+\u{2038}", ASKED);
        assert_eq!(texts(&out), ["a+299", "a+298", "a+297"]);
    }

    #[test]
    fn at_most_sixteen_records_are_probed() {
        // The oldest of 17 is the only one that fits inline math.
        let mut formulas = vec!["x+y+z+a+b".to_owned()];
        formulas.extend((0..16).map(|i| format!("x+y+z+`+{i}")));
        let formulas: Vec<&str> = formulas.iter().map(String::as_str).collect();
        assert_eq!(texts(&propose(&formulas, "x+y+z+\u{2038}", AUTO)).len(), 0);
        assert_eq!(
            texts(&propose(&formulas[..16], "x+y+z+\u{2038}", AUTO)),
            ["a+b"]
        );
    }

    #[test]
    fn a_tail_after_an_empty_formula_finds_any_record_that_fits() {
        // The only one that ends in the tail is older than 19 that do not.
        let mut formulas = vec!["u + v = w + 1".to_owned()];
        formulas.extend((0..19).map(|i| format!("p + q = r + s_{i}")));
        let formulas: Vec<&str> = formulas.iter().map(String::as_str).collect();
        assert_eq!(
            texts(&propose(&formulas, "\u{2038} + 1", ASKED)),
            ["u + v = w"]
        );
    }

    #[test]
    fn checking_stops_at_the_byte_limit() {
        let mut memory = Memory::new(MemoryConfig {
            max_formula_bytes: 3_000,
            ..MemoryConfig::default()
        });
        let long = "x+".repeat(1_400);
        for i in 0..3 {
            let formula = format!("{long}{i}+{i}");
            assert_eq!(
                memory.set_origin(&i.to_string(), [formula.as_str()]).added,
                1
            );
        }
        let engine = Engine::new(EngineConfig::default()).unwrap_or_else(|e| panic!("{e}"));
        let request = CompletionRequest::new(long.as_str(), long.len()).with_trigger(ASKED);
        let context = engine
            .context(&request)
            .unwrap_or_else(|e| panic!("{e}"))
            .unwrap_or_else(|| panic!("no context"));
        let mut out = Vec::new();
        memory.proposals(&context.view(), &mut out);
        // Two results of 2,803 bytes fit in 8,000; the third does not.
        assert_eq!(out.len(), 2);
    }
}
