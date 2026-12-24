//! Commands, macros and delimiters (design sections 6.1 and 6.2).

// `Engine::complete` is what calls this, and it does not yet.
#![cfg_attr(not(test), allow(dead_code))]

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashSet;

use katex_catalog::{Command, Completion, Environment, Tier};

use super::context::Site;
use super::popular::{DELIMITER_ORDER, ENV_ORDER};
use super::rank;
use super::types::{Candidate, CandidateKind, CandidateSource, ContextKind, TabStop, TextEdit};
use super::validate::{self, Shape};
use crate::grammar::{GrammarState, Macro};
use crate::{MathMode, Span, Token, TokenKind, next_token};

/// The `\left` pairs, as opener and mate.
const PAIRS: [(&str, &str); 4] = [("(", ")"), ("[", "]"), ("\\{", "\\}"), ("|", "|")];

/// The delimiters that only close: one of these after the cursor belongs to an
/// outer construct, not to the `\left` being typed.
const CLOSING: [&str; 21] = [
    ")",
    ">",
    "]",
    "\\gt",
    "\\rVert",
    "\\rang",
    "\\rangle",
    "\\rbrace",
    "\\rbrack",
    "\\rceil",
    "\\rfloor",
    "\\rgroup",
    "\\rmoustache",
    "\\rparen",
    "\\rvert",
    "\\}",
    "\u{2309}",
    "\u{230B}",
    "\u{23B1}",
    "\u{27E9}",
    "\u{27EF}",
];

/// From this many bytes on, a prefix of `\begin` lists the `\beg` templates.
const BEGIN_TYPED: usize = "\\beg".len();

/// How many templates `\beg` lists.
const BEGIN_TEMPLATES: usize = 5;

/// What [`candidates`] found.
#[derive(Debug)]
pub(super) struct Found {
    /// Best first, each accepted by the validator.
    pub(super) candidates: Vec<Candidate>,
    /// Whether names that fit were left untried because `limit` was reached.
    pub(super) more: bool,
}

/// The built-in candidates of a command or delimiter context, at most `limit`
/// of them, best first. Other kinds of context give none.
///
/// `source` and `site` are those of [`locate`](super::context::locate), and
/// `macros` its two lists: the config's, then the request's, which wins.
/// `mode` is the request's; it only decides how environment templates are laid
/// out.
///
/// Every edit replaces `site.replace`. Edit ranges and tab stops are in
/// **bytes**: the caller converts them. Preselection, merging and positions are
/// the caller's too.
pub(super) fn candidates(
    site: &Site<'_>,
    source: &str,
    mode: MathMode,
    macros: [&[Macro]; 2],
    limit: usize,
) -> Found {
    let place = Place {
        state: &site.state,
        source,
        replace: site.replace,
        script: site.state.pending_script().is_some(),
        display: mode == MathMode::Display,
        judged: RefCell::new(Vec::new()),
    };
    let mut prospects = match site.kind {
        ContextKind::Command { prefix } => {
            let next = significant(&source[site.replace.end as usize..]).next();
            command_prospects(&site.state, prefix, next.map(|t| t.text), macros)
        }
        ContextKind::Delimiter { prefix } => delimiter_prospects(prefix),
        _ => Vec::new(),
    };
    prospects.sort_by(|a, b| rank::order((a.score, &a.label), (b.score, &b.label)));

    let after_left = matches!(site.kind, ContextKind::Delimiter { .. })
        && follows_left(&source[..site.replace.start as usize]);
    let mut left = prospects.into_iter();
    let mut candidates = Vec::new();
    while candidates.len() < limit {
        let Some(prospect) = left.next() else { break };
        candidates.extend(place.candidate(prospect, after_left));
    }
    Found {
        candidates,
        more: left.len() > 0,
    }
}

/// A name that fits what is typed, before any of its shapes is tried.
struct Prospect<'a> {
    score: f32,
    label: Cow<'a, str>,
    what: What<'a>,
}

enum What<'a> {
    Command(&'static Command, Completion),
    Macro {
        name: &'a str,
        parameters: u8,
        source: CandidateSource,
    },
    /// The `\left` pair at this index of [`PAIRS`].
    Pair(usize),
    /// `\left` or `\begin` alone, for what already follows it.
    Opener(&'static str),
    /// The template of an environment, offered for `filter` typed.
    Environment {
        environment: &'static Environment,
        completion: Completion,
        filter: String,
    },
    Delimiter(&'static str),
}

/// The catalog commands, macros and environment templates that the word
/// `typed`, with its `\`, may mean. `next` is the text of the token that
/// follows the word.
///
/// An opening delimiter there is that of `\left`, and a `{` that of the name of
/// `\begin`: the word alone is offered then, with no pair or template that
/// would leave the old one behind.
fn command_prospects<'a>(
    state: &'a GrammarState,
    typed: &str,
    next: Option<&str>,
    macros: [&'a [Macro]; 2],
) -> Vec<Prospect<'a>> {
    let mut list = Vec::new();
    // A definition in the formula hides the request's, which hides the
    // config's, which hides the catalog's.
    let mut defined = HashSet::new();
    let [config, request] = macros;
    let in_formula = state
        .defined_names()
        .into_iter()
        .map(|d| (d.name, d.parameters, CandidateSource::Other));
    let of_host = request
        .iter()
        .chain(config)
        .map(|m| (m.name.as_str(), m.parameters, CandidateSource::HostMacro));
    for (name, parameters, source) in in_formula.chain(of_host) {
        if !defined.insert(name) {
            continue;
        }
        if let Some(score) = rank::macro_name(name, typed) {
            list.push(Prospect {
                score,
                label: Cow::Borrowed(name),
                what: What::Macro {
                    name,
                    parameters,
                    source,
                },
            });
        }
    }

    let mode = state.mode();
    for command in katex_catalog::commands() {
        let Some(completion) = command.completion else {
            continue;
        };
        if defined.contains(command.name) {
            continue;
        }
        let Some(score) = rank::command(command, typed, mode) else {
            continue;
        };
        if command.name != "\\left" {
            list.push(Prospect {
                score,
                label: Cow::Borrowed(command.name),
                what: What::Command(command, completion),
            });
            continue;
        }
        if next.is_some_and(opens) {
            list.push(Prospect {
                score: rank::left_pair(score, 0),
                label: Cow::Borrowed(command.name),
                what: What::Opener(command.name),
            });
            continue;
        }
        let listed = if typed == command.name {
            PAIRS.len()
        } else {
            1
        };
        for (index, (open, close)) in PAIRS.iter().enumerate().take(listed) {
            list.push(Prospect {
                score: rank::left_pair(score, index),
                label: Cow::Owned(format!("\\left{open}{close}")),
                what: What::Pair(index),
            });
        }
    }

    if next != Some("{") {
        environment_prospects(typed, &mut list);
    } else if begins(typed) {
        list.push(Prospect {
            score: rank::begin_template(0),
            label: Cow::Borrowed("\\begin"),
            what: What::Opener("\\begin"),
        });
    }
    list
}

/// Whether `token` is a delimiter that may stand after `\left`, and is not one
/// that only closes.
fn opens(token: &str) -> bool {
    katex_catalog::is_delimiter(token) && !CLOSING.contains(&token)
}

/// Whether enough of `\begin` is typed to offer it.
fn begins(typed: &str) -> bool {
    typed.len() >= BEGIN_TYPED && "\\begin".starts_with(typed)
}

/// The `\beg` templates, and those of the environments whose name is typed as
/// a command (`\pma`).
fn environment_prospects(typed: &str, list: &mut Vec<Prospect<'_>>) {
    let mut push = |score, environment: &'static Environment, filter| {
        if let Some(completion) = environment.completion {
            list.push(Prospect {
                score,
                label: Cow::Borrowed(environment.name),
                what: What::Environment {
                    environment,
                    completion,
                    filter,
                },
            });
        }
    };
    if begins(typed) {
        let core = ENV_ORDER
            .iter()
            .filter_map(|name| katex_catalog::environment(name))
            .filter(|e| e.completion.is_some_and(|c| c.tier == Tier::Core));
        for (index, environment) in core.take(BEGIN_TEMPLATES).enumerate() {
            let filter = format!("\\begin{{{}}}", environment.name);
            push(rank::begin_template(index), environment, filter);
        }
    }
    let Some(name) = typed.strip_prefix('\\').filter(|name| name.len() >= 2) else {
        return;
    };
    for environment in katex_catalog::environments() {
        if environment.name.starts_with(name) {
            let filter = format!("\\{}", environment.name);
            push(rank::environment_shortcut(environment), environment, filter);
        }
    }
}

/// The delimiters that `typed`, which may be empty, fits (section 6.2).
fn delimiter_prospects<'a>(typed: &str) -> Vec<Prospect<'a>> {
    let rest = katex_catalog::delimiters()
        .iter()
        .filter(|d| !DELIMITER_ORDER.contains(d));
    DELIMITER_ORDER
        .iter()
        .chain(rest)
        .enumerate()
        .filter_map(|(index, &delimiter)| {
            let score = if delimiter.starts_with(typed) {
                rank::delimiter(index)
            } else {
                // Only the case differs: the row that commands have for it.
                rank::macro_name(delimiter, typed)?
            };
            Some(Prospect {
                score,
                label: Cow::Borrowed(delimiter),
                what: What::Delimiter(delimiter),
            })
        })
        .collect()
}

/// A shape of a candidate: a new text and the places in it to fill in.
#[derive(Clone)]
struct Draft {
    text: String,
    /// Byte ranges in `text`, in the order to visit them.
    stops: Vec<Span>,
}

impl Draft {
    fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            stops: Vec::new(),
        }
    }

    /// The text inside braces, for the operand of a `^` or `_`.
    fn braced(&self) -> Self {
        let shift = |stop: &Span| Span {
            start: stop.start + 1,
            end: stop.end + 1,
        };
        Self {
            text: format!("{{{}}}", self.text),
            stops: self.stops.iter().map(shift).collect(),
        }
    }

    /// The template of a catalog command: its snippet without the `${n}`, or
    /// else its insert text.
    ///
    /// Where the insert text differs from the stripped snippet, it fills the
    /// slots that the grammar refuses empty (`\color{x}`), and the stops cover
    /// the filling.
    fn template(completion: Completion) -> Self {
        let Some(snippet) = completion.snippet else {
            return Self::plain(completion.insert_text);
        };
        let stripped = Self::stripped(snippet);
        if stripped.text == completion.insert_text {
            return stripped;
        }
        let text = completion.insert_text;
        let stops = text
            .match_indices('{')
            .filter_map(|(open, _)| {
                let length = text[open + 1..].find('}')?;
                Some(span(open + 1, open + 1 + length))
            })
            .collect();
        Self {
            text: text.to_owned(),
            stops,
        }
    }

    /// A snippet without its `${n}`, with a stop where each stood.
    fn stripped(snippet: &str) -> Self {
        let mut draft = Self::plain(String::new());
        let mut rest = snippet;
        while let Some((before, after)) = rest.split_once("${") {
            draft.text.push_str(before);
            draft.stops.push(span(draft.text.len(), draft.text.len()));
            rest = after.split_once('}').map_or("", |(_, tail)| tail);
        }
        draft.text.push_str(rest);
        draft
    }

    /// The whole environment of a catalog snippet, and its `\begin` alone. In
    /// display math the body stands on a line of its own.
    fn environment(snippet: &str, display: bool) -> (Self, Self) {
        let Some((begin, end)) = snippet.split_once(" ${1} ") else {
            let whole = Self::stripped(snippet);
            return (whole.clone(), whole);
        };
        let (before, after) = if display { ("\n  ", "\n") } else { (" ", " ") };
        let at = begin.len() + before.len();
        let whole = Self {
            text: [begin, before, after, end].concat(),
            stops: vec![span(at, at)],
        };
        (whole, Self::plain(begin))
    }

    /// `\name{}…{}`, with a stop in each pair of braces.
    fn call(name: &str, parameters: u8) -> Self {
        let mut draft = Self::plain(name);
        for _ in 0..parameters {
            let at = draft.text.len() + 1;
            draft.text.push_str("{}");
            draft.stops.push(span(at, at));
        }
        draft
    }
}

/// What a candidate takes from the shape that the validator chose.
struct Shaped {
    draft: Draft,
    filter_text: String,
    kind: CandidateKind,
    source: CandidateSource,
    detail: &'static str,
}

/// Where the shapes of one request are tried.
struct Place<'a> {
    /// Has read `source[..replace.start]`.
    state: &'a GrammarState,
    source: &'a str,
    replace: Span,
    /// A `^` or `_` waits for its operand.
    script: bool,
    display: bool,
    /// What [`Place::choose_closing`] has found so far.
    judged: RefCell<Vec<Judged>>,
}

/// What is known of a larger shape that leaves one state.
struct Judged {
    larger: GrammarState,
    /// Whether it reads all that follows.
    reads_all: bool,
    /// The choices made against smaller shapes.
    choices: Vec<(Smaller, Option<Shape>)>,
}

/// What tells one smaller shape from another when what follows is read.
#[derive(PartialEq, Eq)]
enum Smaller {
    /// The opener of a `\left`: its delimiter changes nothing that is read
    /// later, only the mate that [`GrammarState::closers`] writes.
    Left,
    /// The state that it leaves, or `None` if it is refused.
    State(Option<GrammarState>),
}

impl Place<'_> {
    /// The candidate of a prospect, in the first of its shapes that the
    /// validator takes.
    fn candidate(&self, prospect: Prospect<'_>, after_left: bool) -> Option<Candidate> {
        let Prospect { score, label, what } = prospect;
        let shaped = match what {
            What::Command(command, completion) => self.command(command, completion),
            What::Macro {
                name,
                parameters,
                source,
            } => self.of_macro(name, parameters, source),
            What::Pair(index) => self.pair(index),
            What::Opener(name) => self.opener(name),
            What::Environment {
                environment,
                completion,
                filter,
            } => self.environment(environment, completion, filter),
            What::Delimiter(delimiter) => self.delimiter(delimiter, after_left),
        }?;
        let tab_stops = shaped
            .draft
            .stops
            .iter()
            .zip(1..)
            .map(|(&range, index)| TabStop::new(index, range))
            .collect();
        Some(Candidate {
            label: label.into_owned(),
            filter_text: shaped.filter_text,
            kind: shaped.kind,
            source: shaped.source,
            edit: TextEdit {
                range: self.replace,
                new_text: shaped.draft.text,
            },
            tab_stops,
            score,
            detail: shaped.detail.to_owned(),
            data: None,
        })
    }

    fn command(&self, command: &Command, completion: Completion) -> Option<Shaped> {
        let draft = self.named(command, &Draft::template(completion))?;
        Some(Shaped {
            kind: if draft.stops.is_empty() {
                CandidateKind::Command
            } else {
                CandidateKind::Snippet
            },
            draft,
            filter_text: command.name.to_owned(),
            source: CandidateSource::Catalog,
            detail: command.category,
        })
    }

    /// `\name{}…{}`, then bare.
    fn of_macro(&self, name: &str, parameters: u8, source: CandidateSource) -> Option<Shaped> {
        let call = Draft::call(name, parameters);
        let bare = Draft::plain(name);
        let reuse = parameters > 0 && self.rest_starts_with('{');
        let shapes = if reuse {
            [&bare, &call]
        } else {
            [&call, &bare]
        };
        Some(Shaped {
            draft: self.first(shapes).or_else(|| self.operand(&call))?,
            filter_text: name.to_owned(),
            kind: CandidateKind::Macro,
            source,
            detail: if source == CandidateSource::HostMacro {
                "host macro"
            } else {
                "defined in the formula"
            },
        })
    }

    fn pair(&self, index: usize) -> Option<Shaped> {
        let (open, close) = PAIRS[index];
        let opener = format!("\\left{open}");
        let at = opener.len();
        let pair = Draft {
            text: format!("{opener}\\right{close}"),
            stops: vec![span(at, at)],
        };
        let smaller = Draft::plain(opener);
        Some(Shaped {
            draft: self
                .choose_closing(&pair, &smaller, true)
                .or_else(|| self.operand(&pair))?,
            filter_text: "\\left".to_owned(),
            kind: CandidateKind::Snippet,
            source: CandidateSource::Catalog,
            detail: katex_catalog::command("\\left").map_or("", |c| c.category),
        })
    }

    fn opener(&self, name: &str) -> Option<Shaped> {
        Some(Shaped {
            draft: self.first([&Draft::plain(name)])?,
            filter_text: name.to_owned(),
            kind: CandidateKind::Command,
            source: CandidateSource::Catalog,
            detail: katex_catalog::command(name).map_or("", |c| c.category),
        })
    }

    fn environment(
        &self,
        environment: &Environment,
        completion: Completion,
        filter_text: String,
    ) -> Option<Shaped> {
        let (whole, begin) = Draft::environment(completion.snippet?, self.display);
        Some(Shaped {
            draft: self
                .choose_closing(&whole, &begin, false)
                .or_else(|| self.operand(&whole))?,
            filter_text,
            kind: CandidateKind::Environment,
            source: CandidateSource::Catalog,
            detail: environment.category,
        })
    }

    fn delimiter(&self, delimiter: &str, after_left: bool) -> Option<Shaped> {
        let alone = Draft::plain(delimiter);
        let pair = after_left.then(|| self.with_mate(delimiter)).flatten();
        let draft = match pair {
            Some(pair) => self.choose_closing(&pair, &alone, true),
            None => self.first([&alone]),
        }?;
        Some(Shaped {
            draft,
            filter_text: delimiter.to_owned(),
            kind: CandidateKind::Delimiter,
            source: CandidateSource::Catalog,
            detail: "delimiter",
        })
    }

    /// The shape of a catalog command (section 6.1).
    fn named(&self, command: &Command, template: &Draft) -> Option<Draft> {
        let name = command.name;
        let bare = Draft::plain(name);
        let takes_arguments = !command.args.is_empty();
        let reuse = takes_arguments && self.rest_starts_with('{')
            || command.optional_args > 0 && self.rest_starts_with('[');
        let found = if adds_only_scripts(name, &template.text) {
            self.choose(template, &bare)
        } else if template.text == name {
            self.first([&bare])
        } else if reuse {
            self.first([&bare, template])
        } else {
            self.first([template, &bare])
        };
        found.or_else(|| self.operand(template))
    }

    /// `d‸\right<mate>` for the delimiter `d` of a `\left`. The mate is the one
    /// that [`GrammarState::closers`] writes.
    fn with_mate(&self, delimiter: &str) -> Option<Draft> {
        let mut state = self.state.clone();
        state
            .feed(next_token(delimiter, 0, false)?.terminal())
            .ok()?;
        let closers = state.closers();
        let close = &closers.steps.first()?.text;
        close.starts_with("\\right").then(|| Draft {
            text: format!("{delimiter}{close}"),
            stops: vec![span(delimiter.len(), delimiter.len())],
        })
    }

    /// Whether what follows the replaced range, past any space and comment,
    /// starts with `c`.
    fn rest_starts_with(&self, c: char) -> bool {
        significant(&self.source[self.replace.end as usize..])
            .next()
            .is_some_and(|t| t.text.starts_with(c))
    }

    /// The draft with a space after a last word that a following letter would
    /// otherwise join.
    fn glued(&self, draft: &Draft) -> Draft {
        let mut draft = draft.clone();
        let rest = &self.source[self.replace.end as usize..];
        if ends_in_control_word(&draft.text) && rest.starts_with(is_name_char) {
            draft.text.push(' ');
        }
        draft
    }

    /// The first of the shapes that may replace the range.
    fn first<'d>(&self, shapes: impl IntoIterator<Item = &'d Draft>) -> Option<Draft> {
        shapes
            .into_iter()
            .map(|d| self.glued(d))
            .find(|d| validate::accepts(self.state, self.source, self.replace, &d.text))
    }

    /// Step 3 of section 8, for a shape that has a smaller one.
    fn choose(&self, larger: &Draft, smaller: &Draft) -> Option<Draft> {
        let (larger, smaller) = (self.glued(larger), self.glued(smaller));
        Some(match self.shape(&larger, &smaller)? {
            Shape::Larger => larger,
            Shape::Smaller => smaller,
        })
    }

    fn shape(&self, larger: &Draft, smaller: &Draft) -> Option<Shape> {
        validate::choose_shape(
            self.state,
            self.source,
            self.replace,
            &larger.text,
            &smaller.text,
        )
    }

    /// [`Place::choose`] for a larger shape that writes its own closer.
    ///
    /// Step 3 of section 8 then reads all that follows several times, and one
    /// request asks it of up to five shapes. Two facts spare most of that
    /// without changing the choice. A larger shape that reads all that follows
    /// is taken, as no smaller one can read further. And the choice depends on
    /// the shapes only through what they leave to be read, which the pairs of
    /// `\left` share (`left`), and so do environments once closed.
    fn choose_closing(&self, larger: &Draft, smaller: &Draft, left: bool) -> Option<Draft> {
        let Some(large) = self.after(&self.glued(larger).text) else {
            return self.choose(larger, smaller);
        };
        let small = if left {
            Smaller::Left
        } else {
            Smaller::State(self.after(&self.glued(smaller).text))
        };
        let mut judged = self.judged.borrow_mut();
        let index = judged
            .iter()
            .position(|j| j.larger == large)
            .unwrap_or_else(|| {
                judged.push(Judged {
                    reads_all: self.reads_all(large.clone()),
                    larger: large,
                    choices: Vec::new(),
                });
                judged.len() - 1
            });
        let known = &mut judged[index];
        let shape = if known.reads_all {
            Some(Shape::Larger)
        } else if let Some((_, shape)) = known.choices.iter().find(|(s, _)| *s == small) {
            *shape
        } else {
            let shape = self.shape(&self.glued(larger), &self.glued(smaller));
            known.choices.push((small, shape));
            shape
        };
        shape.map(|shape| match shape {
            Shape::Larger => self.glued(larger),
            Shape::Smaller => self.glued(smaller),
        })
    }

    /// The state once `text` is read in place of the range, unless a token of
    /// it is refused.
    fn after(&self, text: &str) -> Option<GrammarState> {
        let mut state = self.state.clone();
        let mut at = 0;
        while let Some(token) = next_token(text, at, state.lex_mode()) {
            state.feed(token.terminal()).ok()?;
            at = token.span.end as usize;
        }
        Some(state)
    }

    /// Whether no token of what follows the range is refused.
    fn reads_all(&self, mut state: GrammarState) -> bool {
        let rest = &self.source[self.replace.end as usize..];
        let mut at = 0;
        while let Some(token) = next_token(rest, at, state.lex_mode()) {
            if state.feed(token.terminal()).is_err() {
                return false;
            }
            at = token.span.end as usize;
        }
        true
    }

    /// `{template}`, which only a waiting `^` or `_` asks for.
    fn operand(&self, template: &Draft) -> Option<Draft> {
        if self.script {
            self.first([&template.braced()])
        } else {
            None
        }
    }
}

/// Whether `template` is `name` followed by empty scripts only.
fn adds_only_scripts(name: &str, template: &str) -> bool {
    let Some(mut rest) = template.strip_prefix(name).filter(|r| !r.is_empty()) else {
        return false;
    };
    while let Some(after) = rest
        .strip_prefix("_{}")
        .or_else(|| rest.strip_prefix("^{}"))
    {
        rest = after;
    }
    rest.is_empty()
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '@'
}

/// Whether the last word of `text` is a control word.
fn ends_in_control_word(text: &str) -> bool {
    let before = text.trim_end_matches(is_name_char);
    let backslashes = before.len() - before.trim_end_matches('\\').len();
    before.len() < text.len() && backslashes % 2 == 1
}

/// Whether the delimiter that comes next is that of a `\left`.
fn follows_left(before: &str) -> bool {
    significant(before)
        .last()
        .is_some_and(|t| t.text == "\\left")
}

/// The tokens of `source` that are neither space nor comment.
fn significant(source: &str) -> impl Iterator<Item = Token<'_>> {
    std::iter::successors(next_token(source, 0, false), |token| {
        next_token(source, token.span.end as usize, false)
    })
    .filter(|t| !matches!(t.kind, TokenKind::Space | TokenKind::Comment { .. }))
}

fn span(start: usize, end: usize) -> Span {
    let offset = |byte| u32::try_from(byte).unwrap_or(u32::MAX);
    Span {
        start: offset(start),
        end: offset(end),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Found, candidates};
    use crate::engine::context::locate;
    use crate::engine::types::{Candidate, CandidateKind, CandidateSource};
    use crate::grammar::{Grammar, Macro, Strictness, feed_source};
    use crate::{MathMode, PositionEncoding, Span};

    /// Marks the cursor.
    const CURSOR: char = '\u{2038}';

    fn grammar(mode: MathMode, strictness: Strictness, macros: &[Macro]) -> Arc<Grammar> {
        Grammar::new(mode, strictness, macros).unwrap_or_else(|e| panic!("{e}"))
    }

    fn run(
        grammar: &Arc<Grammar>,
        marked: &str,
        mode: MathMode,
        macros: &[Macro],
        limit: usize,
    ) -> Found {
        let cursor = marked.find(CURSOR).unwrap_or_else(|| panic!("{marked}"));
        let source = marked.replace(CURSOR, "");
        let at = u32::try_from(cursor).unwrap_or(0);
        let selection = Span { start: at, end: at };
        let utf8 = PositionEncoding::Utf8;
        match locate(&source, selection, utf8, grammar, [macros, &[]]) {
            Some(site) => candidates(&site, &source, mode, [macros, &[]], limit),
            None => Found {
                candidates: Vec::new(),
                more: false,
            },
        }
    }

    fn found_in(marked: &str, mode: MathMode, macros: &[Macro], limit: usize) -> Vec<Candidate> {
        let grammar = grammar(mode, Strictness::Default, macros);
        run(&grammar, marked, mode, macros, limit).candidates
    }

    fn found(marked: &str) -> Vec<Candidate> {
        found_in(marked, MathMode::Inline, &[], 3)
    }

    fn texts(candidates: &[Candidate]) -> Vec<&str> {
        candidates
            .iter()
            .map(|c| c.edit.new_text.as_str())
            .collect()
    }

    fn labels(candidates: &[Candidate]) -> Vec<&str> {
        candidates.iter().map(|c| c.label.as_str()).collect()
    }

    fn stops(candidate: &Candidate) -> Vec<(u8, u32, u32)> {
        candidate
            .tab_stops
            .iter()
            .map(|s| (s.index, s.range.start, s.range.end))
            .collect()
    }

    #[track_caller]
    fn assert_top(cases: &[(&str, [&str; 3])]) {
        for &(marked, expected) in cases {
            assert_eq!(labels(&found(marked)), expected, "{marked}");
        }
    }

    #[test]
    fn the_command_rows_of_table_9_2() {
        assert_top(&[
            ("\\al\u{2038}", ["\\alpha", "\\alef", "\\aleph"]),
            ("\\s\u{2038}", ["\\sqrt", "\\sum", "\\sin"]),
            ("\\sq\u{2038}", ["\\sqrt", "\\sqcap", "\\sqcup"]),
            ("\\fr\u{2038}", ["\\frac", "\\frak", "\\frown"]),
            ("\\e\u{2038}", ["\\exp", "\\epsilon", "\\exists"]),
            ("\\le\u{2038}", ["\\le", "\\left()", "\\leq"]),
            ("x \\in \\R\u{2038}", ["\\R", "\\Rightarrow", "\\Re"]),
            ("\\be\u{2038}", ["\\beta", "\\beth", "\\because"]),
            ("\\in\u{2038}", ["\\in", "\\int", "\\infty"]),
            ("\\su\u{2038}", ["\\sum", "\\subset", "\\subseteq"]),
            ("\\int\u{2038}", ["\\int", "\\intop", "\\intercal"]),
            ("\\c\u{2038}", ["\\cdot", "\\cos", "\\cdots"]),
            ("\\cd\u{2038}", ["\\cdot", "\\cdots", "\\cdotp"]),
            ("\\m\u{2038}", ["\\mathbf", "\\mathbb", "\\mathcal"]),
            ("\\p\u{2038}", ["\\partial", "\\pi", "\\phi"]),
            ("\\l\u{2038}", ["\\left()", "\\lim", "\\leq"]),
            ("\\left\u{2038}", ["\\left()", "\\left[]", "\\left\\{\\}"]),
            ("\\th\u{2038}", ["\\th", "\\theta", "\\thetasym"]),
            ("\\ne\u{2038}", ["\\ne", "\\neq", "\\neg"]),
            ("\\la\u{2038}", ["\\lambda", "\\langle", "\\land"]),
            ("\\pm\u{2038}", ["\\pm", "\\pmb", "\\pmod"]),
            ("\\al\u{2038}pha + 1", ["\\alpha", "\\alef", "\\aleph"]),
            (
                "{ \\begin{matrix} a & \\al\u{2038}",
                ["\\alpha", "\\alef", "\\aleph"],
            ),
            ("\\text{\\a\u{2038}", ["\\aa", "\\ae", "\\AA"]),
            ("x^\\sq\u{2038}", ["\\sqrt", "\\sqcap", "\\sqcup"]),
            ("\\su\u{2038} _{i=1}", ["\\sum", "\\subset", "\\subseteq"]),
            ("\\sq\u{2038}{x}", ["\\sqrt", "\\sqcap", "\\sqcup"]),
            ("\\left( \\mi\u{2038}", ["\\mid", "\\min", "\\middle"]),
            (
                "\\ri\u{2038}",
                ["\\rightarrow", "\\risingdotseq", "\\rightarrowtail"],
            ),
            (
                "\\begin{aligned} a \\e\u{2038}",
                ["\\exp", "\\epsilon", "\\exists"],
            ),
            (
                "\\left( \\r\u{2038}",
                ["\\right", "\\rangle", "\\rightarrow"],
            ),
        ]);
        // The closer `\right)` comes before these, from `structure`.
        let close = found("\\left( x \\ri\u{2038}");
        assert_eq!(labels(&close)[..2], ["\\right", "\\rightarrow"]);
        assert_eq!(labels(&found("\\df\u{2038}")), ["\\dfrac"]);
        for nothing in ["\\\\sq\u{2038}", "\\unknowncommand\u{2038}", "x^\u{2038}2"] {
            assert!(found(nothing).is_empty(), "{nothing}");
        }
    }

    #[test]
    fn a_host_macro_follows_the_exact_name() {
        let macros = [Macro::new("\\RR", "\\mathbb{R}")];
        let list = found_in("\\R\u{2038}", MathMode::Inline, &macros, 3);
        assert_eq!(labels(&list), ["\\R", "\\RR", "\\Rightarrow"]);
        assert_eq!(list[1].kind, CandidateKind::Macro);
        assert_eq!(list[1].source, CandidateSource::HostMacro);
    }

    #[test]
    fn macros_take_braces_and_replace_the_catalog_entry() {
        let macros = [Macro::new("\\pair", "(#1, #2)"), Macro::new("\\alpha", "a")];
        let list = found_in("\\pai\u{2038}", MathMode::Inline, &macros, 1);
        assert_eq!(texts(&list), ["\\pair{}{}"]);
        assert_eq!(stops(&list[0]), [(1, 6, 6), (2, 8, 8)]);
        let list = found_in("\\pai\u{2038}{x}", MathMode::Inline, &macros, 1);
        assert_eq!(texts(&list), ["\\pair"]);
        let half = [Macro::new("\\half", "\\sqrt{#1}")];
        let list = found_in("x^\\hal\u{2038}", MathMode::Inline, &half, 1);
        assert_eq!(texts(&list), ["{\\half{}}"]);
        let list = found_in("\\alph\u{2038}", MathMode::Inline, &macros, 9);
        assert_eq!(texts(&list), ["\\alpha", "\\Alpha"]);
        assert_eq!(list[0].source, CandidateSource::HostMacro);
    }

    #[test]
    fn a_name_that_the_formula_defines_is_offered() {
        let list = found("\\def\\zz#1{#1} \\z\u{2038}");
        assert_eq!(list[0].edit.new_text, "\\zz{}");
        assert_eq!(list[0].source, CandidateSource::Other);
        // It hides the host's macro of the same name.
        let macros = [Macro::new("\\zz", "z")];
        let list = found_in("\\def\\zz#1{#1} \\zz\u{2038}", MathMode::Inline, &macros, 9);
        assert_eq!(texts(&list), ["\\zz{}"]);
    }

    #[test]
    fn templates_have_their_stops() {
        let dfrac = &found("\\dfr\u{2038}")[0];
        assert_eq!(dfrac.edit.new_text, "\\dfrac{}{}");
        assert_eq!(dfrac.kind, CandidateKind::Snippet);
        assert_eq!(stops(dfrac), [(1, 7, 7), (2, 9, 9)]);
        let sum = &found("\\sum\u{2038}")[0];
        assert_eq!(sum.edit.new_text, "\\sum_{}^{}");
        assert_eq!(stops(sum), [(1, 6, 6), (2, 9, 9)]);
        let root = &found("x^\\sq\u{2038}")[0];
        assert_eq!(root.edit.new_text, "{\\sqrt{}}");
        assert_eq!(stops(root), [(1, 7, 7)]);
        let operand = &found("x_\\su\u{2038}")[0];
        assert_eq!(operand.edit.new_text, "{\\sum_{}^{}}");
    }

    #[test]
    fn exp_is_bare() {
        let exp = &found("\\exp\u{2038}")[0];
        assert_eq!(exp.edit.new_text, "\\exp");
        assert_eq!(exp.tab_stops, []);
        assert_eq!(exp.kind, CandidateKind::Command);
    }

    /// Tab stops as index, start and end.
    type Stops = &'static [(u8, u32, u32)];

    /// The grammar refuses these empty, so they carry a filling.
    #[test]
    fn refused_empty_slots_are_filled() {
        let cases: [(&str, &str, Stops); 5] = [
            ("\\color", "\\color{x}", &[(1, 7, 8)]),
            (
                "\\colorbox",
                "\\colorbox{x}{x}",
                &[(1, 10, 11), (2, 13, 14)],
            ),
            (
                "\\fcolorbox",
                "\\fcolorbox{x}{x}{x}",
                &[(1, 11, 12), (2, 14, 15), (3, 17, 18)],
            ),
            (
                "\\textcolor",
                "\\textcolor{x}{x}",
                &[(1, 11, 12), (2, 14, 15)],
            ),
            ("\\hspace", "\\hspace{1em}", &[(1, 8, 11)]),
        ];
        for (name, text, expected) in cases {
            let marked = format!("{name}{CURSOR}");
            let first = &found(&marked)[0];
            assert_eq!(first.edit.new_text, text);
            assert_eq!(stops(first), expected, "{name}");
        }
    }

    #[test]
    fn an_argument_that_is_there_is_reused() {
        for marked in ["\\sq\u{2038}{x}", "\\sq\u{2038} {x}", "\\sq\u{2038}[3]{x}"] {
            assert_eq!(found(marked)[0].edit.new_text, "\\sqrt", "{marked}");
        }
        assert_eq!(found("\\fra\u{2038}{a}{b}")[0].edit.new_text, "\\frac");
        // `[` is not an argument of `\frac`.
        assert_eq!(found("\\fra\u{2038}[")[0].edit.new_text, "\\frac{}{}");
    }

    #[test]
    fn a_word_is_not_glued_to_a_letter() {
        assert_eq!(found("\\alph\u{2038}2")[0].edit.new_text, "\\alpha");
        assert_eq!(found("\\alphx\u{2038}x")[..], []);
        assert_eq!(found("\\al\u{2038}x")[0].edit.new_text, "\\alpha ");
        let angle = found("\\left\\lang\u{2038}x");
        assert_eq!(angle[0].edit.new_text, "\\langle\\right\\rangle ");
    }

    #[test]
    fn scripts_give_way_to_the_ones_that_follow() {
        for marked in ["\\su\u{2038} _{i=1}", "\\su\u{2038}\\limits_{i}"] {
            let first = &found(marked)[0];
            assert_eq!(first.edit.new_text, "\\sum", "{marked}");
            assert_eq!(first.tab_stops, []);
        }
    }

    #[test]
    fn the_left_pairs() {
        let list = found_in("\\left\u{2038}", MathMode::Inline, &[], 4);
        assert_eq!(
            texts(&list),
            [
                "\\left(\\right)",
                "\\left[\\right]",
                "\\left\\{\\right\\}",
                "\\left|\\right|"
            ]
        );
        assert_eq!(stops(&list[0]), [(1, 6, 6)]);
        assert_eq!(stops(&list[2]), [(1, 7, 7)]);
        let list = found("\\left\u{2038} x \\right)");
        assert_eq!(texts(&list), ["\\left(", "\\left[", "\\left\\{"]);
        assert!(list.iter().all(|c| c.tab_stops.is_empty()));
        assert_eq!(
            found("x^\\lef\u{2038}")[0].edit.new_text,
            "{\\left(\\right)}"
        );
    }

    #[test]
    fn delimiters_after_left_big_and_middle() {
        // A row break and four letters.
        assert_eq!(texts(&found("\\\\left \u{2038}")), [""; 0]);
        let list = found("\\left \u{2038}");
        assert_eq!(texts(&list), ["(\\right)", "[\\right]", "\\{\\right\\}"]);
        assert_eq!(labels(&list), ["(", "[", "\\{"]);
        assert_eq!(stops(&list[0]), [(1, 1, 1)]);
        assert_eq!(list[0].kind, CandidateKind::Delimiter);
        assert_eq!(
            texts(&found("\\left \u{2038} x \\right)")),
            ["(", "[", "\\{"]
        );
        assert_eq!(texts(&found("\\big \u{2038}")), ["(", "[", "\\{"]);
        let middle = found("\\left( a \\middle \u{2038}");
        assert_eq!(texts(&middle), ["(", "[", "\\{"]);
        let word = found("\\left\\lan\u{2038}");
        assert_eq!(
            texts(&word),
            ["\\langle\\right\\rangle", "\\lang\\right\\lang"]
        );
        assert_eq!(texts(&found("\\big\\lV\u{2038}")), ["\\lVert", "\\lvert"]);
        // Case alone differs.
        assert!(labels(&found("\\big\\lv\u{2038}")).contains(&"\\lVert"));
        // Every delimiter but the few the grammar refuses here.
        let all = found_in("\\big \u{2038}", MathMode::Inline, &[], usize::MAX);
        assert_eq!(all.len(), katex_catalog::delimiters().len());
        assert_eq!(texts(&all)[8], ".");
    }

    #[test]
    fn environment_templates_from_a_command_word() {
        let list = found("\\pma\u{2038}");
        assert_eq!(labels(&list), ["pmatrix", "pmatrix*"]);
        assert_eq!(list[0].edit.new_text, "\\begin{pmatrix}  \\end{pmatrix}");
        assert_eq!(list[0].filter_text, "\\pmatrix");
        assert_eq!(stops(&list[0]), [(1, 16, 16)]);
        assert_eq!(list[0].kind, CandidateKind::Environment);
        let list = found("\\beg\u{2038}");
        assert_eq!(labels(&list), ["aligned", "pmatrix", "cases"]);
        assert_eq!(list[0].filter_text, "\\begin{aligned}");
        let five = found_in("\\begin\u{2038}", MathMode::Inline, &[], 9);
        assert_eq!(five.len(), 5);
        let display = found_in("\\beg\u{2038}", MathMode::Display, &[], 1);
        assert_eq!(
            display[0].edit.new_text,
            "\\begin{aligned}\n  \n\\end{aligned}"
        );
        assert_eq!(stops(&display[0]), [(1, 18, 18)]);
    }

    #[test]
    fn the_opener_alone_before_its_end() {
        let list = found_in("\\beg\u{2038} x \\end{aligned}", MathMode::Inline, &[], 9);
        assert_eq!(texts(&list), ["\\begin{aligned}"]);
        let list = found("\\pma\u{2038} a & b \\end{pmatrix}");
        assert_eq!(texts(&list), ["\\begin{pmatrix}"]);
        // The `\end` there is the outer one's.
        let list = found("\\begin{aligned} \\beg\u{2038} x \\end{aligned}");
        assert_eq!(list[0].edit.new_text, "\\begin{aligned}  \\end{aligned}");
    }

    #[test]
    fn the_limit_says_whether_more_is_left() {
        let grammar = grammar(MathMode::Inline, Strictness::Default, &[]);
        let ask = |marked, limit| run(&grammar, marked, MathMode::Inline, &[], limit);
        assert!(ask("\\al\u{2038}", 1).more);
        assert!(!ask("\\dfra\u{2038}", 1).more);
        let none = ask("\\al\u{2038}", 0);
        assert!(none.candidates.is_empty() && none.more);
        assert!(!ask("x + \u{2038}", 5).more);
    }

    #[test]
    fn an_opener_that_is_there_is_reused() {
        for marked in [
            "\\left\u{2038}( x \\right)",
            "\\left\u{2038}(x)",
            "\\lef\u{2038}( x \\right)",
            "\\left\u{2038} %c\n( x \\right)",
            "\\le\u{2038}| x |",
        ] {
            let list = found_in(marked, MathMode::Display, &[], 9);
            // `\left` itself, not a longer name such as `\leftarrow`.
            let lefts: Vec<&str> = texts(&list)
                .into_iter()
                .filter(|t| {
                    t.strip_prefix("\\left")
                        .is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_alphabetic()))
                })
                .collect();
            assert_eq!(lefts, ["\\left"], "{marked}");
        }
        // A closer there is the outer construct's, not the opener.
        let list = found("(\\lef\u{2038})");
        assert_eq!(list[0].edit.new_text, "\\left(\\right)");
    }

    #[test]
    fn a_name_in_braces_keeps_its_begin() {
        for marked in [
            "\\beg\u{2038}{matrix}",
            "\\beg\u{2038}{aligned} x \\end{aligned}",
            "\\begi\u{2038}n{aligned} x \\end{aligned}",
        ] {
            let list = found_in(marked, MathMode::Display, &[], usize::MAX);
            assert_eq!(texts(&list), ["\\begin"], "{marked}");
        }
        assert_eq!(texts(&found("\\pma\u{2038}{x}")), [""; 0]);
    }

    #[test]
    fn comments_are_looked_past() {
        let first = |marked| found_in(marked, MathMode::Display, &[], 1).remove(0);
        assert_eq!(first("\\mathb\u{2038}%c\n{R}").edit.new_text, "\\mathbf");
        assert_eq!(first("\\sq\u{2038} %c\n {x}").edit.new_text, "\\sqrt");
        assert_eq!(first("\\left( \\big %\\left\n\u{2038}").edit.new_text, "(");
        assert_eq!(first("\\left %c\n\u{2038}").edit.new_text, "(\\right)");
    }

    #[test]
    fn the_request_hides_the_config() {
        let config = [Macro::new("\\zz", "#1")];
        let request = [Macro::new("\\zz", "z")];
        let grammar = grammar(MathMode::Inline, Strictness::Default, &request);
        let source = "\\z";
        let at = Span { start: 2, end: 2 };
        let lists = [&config[..], &request[..]];
        let site = locate(source, at, PositionEncoding::Utf8, &grammar, lists)
            .unwrap_or_else(|| panic!("{source}"));
        let list = candidates(&site, source, MathMode::Inline, lists, 1).candidates;
        assert_eq!(texts(&list), ["\\zz"]);
    }

    #[test]
    fn one_letter_lists_no_environment() {
        let list = found_in("\\p\u{2038}", MathMode::Inline, &[], usize::MAX);
        assert!(list.iter().all(|c| c.kind != CandidateKind::Environment));
        let list = found_in("\\pm\u{2038}", MathMode::Inline, &[], usize::MAX);
        assert!(list.iter().any(|c| c.kind == CandidateKind::Environment));
    }

    /// The source up to the replaced range, the candidate and its closers.
    fn completed(grammar: &Arc<Grammar>, source: &str, candidate: &Candidate) -> String {
        let before = &source[..candidate.edit.range.start as usize];
        let mut text = [before, &candidate.edit.new_text].concat();
        let mut state = grammar.start();
        assert!(feed_source(&mut state, &text).is_ok(), "{text}");
        let suffix = state.closers().suffix;
        let name = |c: char| c.is_ascii_alphabetic();
        if text.ends_with(name) && suffix.starts_with(name) {
            text.push(' ');
        }
        text + &suffix
    }

    /// Every catalog command, asked for with a lone `\` and by its own name,
    /// in the four places of section 6.
    #[test]
    fn every_catalog_candidate_is_accepted_and_completable() {
        let names: Vec<&str> = katex_catalog::commands()
            .iter()
            .filter(|c| c.completion.is_some())
            .map(|c| c.name)
            .collect();
        for mode in [MathMode::Inline, MathMode::Display] {
            for strictness in [Strictness::Default, Strictness::Error] {
                let grammar = grammar(mode, strictness, &[]);
                for before in ["", "x^", "x_", "\\text{"] {
                    let check = |typed: &str, limit| {
                        let marked = format!("{before}{typed}{CURSOR}");
                        let list = run(&grammar, &marked, mode, &[], limit).candidates;
                        let source = [before, typed].concat();
                        for candidate in &list {
                            let text = completed(&grammar, &source, candidate);
                            let result = grammar.check(&text, PositionEncoding::Utf8);
                            assert!(result.is_valid(), "{marked}: {text}");
                        }
                        list
                    };
                    let all = check("\\", usize::MAX);
                    assert!(all.len() > 100, "{before}: {}", all.len());
                    for name in &names {
                        check(name, 1);
                    }
                }
            }
        }
    }
}
