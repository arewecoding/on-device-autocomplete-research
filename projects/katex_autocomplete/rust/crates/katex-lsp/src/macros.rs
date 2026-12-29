//! LaTeX shims and the `\newcommand` harvest (design 7.4).

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use katex_complete::Macro;

use crate::config::Settings;
use crate::log::{Level, Logger};
use crate::regions::{DocKind, RegionSettings, extract};
use crate::validate::validate;

/// The validation cache and the logged names are emptied past this size, so
/// that a long session of edits cannot grow them without bound.
const MAX_REMEMBERED: usize = 16 << 10;

/// The environments whose body LaTeX does not read (design 7.2).
const VERBATIM: [&str; 6] = [
    "verbatim",
    "verbatim*",
    "Verbatim",
    "lstlisting",
    "minted",
    "comment",
];

/// The always-on definitions for LaTeX documents.
pub(crate) fn shims() -> Vec<Macro> {
    [
        ("\\label", "\\vphantom{#1}"),
        ("\\ref", "\\vphantom{#1}"),
        ("\\eqref", "\\vphantom{#1}"),
        ("\\cite", "\\vphantom{#1}"),
        ("\\intertext", "\\text{#1}"),
        ("\\shortintertext", "\\text{#1}"),
    ]
    .into_iter()
    .map(|(name, expansion)| Macro::new(name, expansion))
    .collect()
}

/// Builds the macro sets of LaTeX documents and caches the validation of each
/// harvested (name, body).
#[derive(Default)]
pub(crate) struct Harvester {
    valid: HashMap<(String, String), bool>,
    /// The dropped macros that have been logged, as (name, unusable).
    logged: HashSet<(String, bool)>,
    /// How often the engine was asked, for the cache tests.
    #[cfg(test)]
    validations: usize,
}

/// A harvested definition that did not make it into the set.
#[derive(Debug, PartialEq, Eq)]
struct Dropped {
    name: String,
    /// The engine refuses it; otherwise its name was taken.
    unusable: bool,
}

impl Harvester {
    /// The macros of a LaTeX document with this `text`: the settings' macros,
    /// the shims and, if `settings.harvest_macros`, the harvest; one
    /// definition for each name, in that order of precedence. Equal inputs
    /// give equal lists, so a caller can compare them.
    pub(crate) fn macro_set(
        &mut self,
        text: &str,
        settings: &Settings,
        logger: &Logger,
    ) -> Vec<Macro> {
        let (set, dropped) = self.merge(text, settings);
        for Dropped { name, unusable } in dropped {
            if self.logged.len() >= MAX_REMEMBERED {
                self.logged.clear();
            }
            if !self.logged.insert((name.clone(), unusable)) {
                continue;
            }
            // The name only: a body is document text.
            if unusable {
                let message = format!("ignored the document's macro {name}: it cannot be used");
                logger.log(Level::Warn, &message);
            } else {
                let message = format!(
                    "ignored a definition of {name} in the document: it is already defined"
                );
                logger.log(Level::Info, &message);
            }
        }
        set
    }

    /// The set of [`macro_set`](Self::macro_set) and what was left out.
    fn merge(&mut self, text: &str, settings: &Settings) -> (Vec<Macro>, Vec<Dropped>) {
        let mut names = HashSet::new();
        let mut set: Vec<Macro> = settings
            .macros
            .iter()
            .cloned()
            .chain(shims())
            .filter(|definition| names.insert(definition.name.clone()))
            .collect();
        let mut dropped = Vec::new();
        if !settings.harvest_macros {
            return (set, dropped);
        }
        for definition in harvest(text) {
            // The declared count is not in the cache key, so it is checked
            // each time.
            let fits = highest_parameter(&definition.body) <= definition.parameters;
            let definition = definition.into_macro();
            if !names.contains(&definition.name) {
                if fits && self.accepts(&definition) {
                    names.insert(definition.name.clone());
                    set.push(definition);
                } else {
                    dropped.push(Dropped {
                        name: definition.name,
                        unusable: true,
                    });
                }
                continue;
            }
            // A settings macro that the engine refuses does not hold its name.
            let holder = set.iter_mut().find(|held| held.name == definition.name);
            match holder {
                Some(held) if !self.accepts(held) && fits && self.accepts(&definition) => {
                    *held = definition;
                }
                _ => dropped.push(Dropped {
                    name: definition.name,
                    unusable: false,
                }),
            }
        }
        (set, dropped)
    }

    /// Whether the engine can take this macro, from the cache if it was asked
    /// before.
    fn accepts(&mut self, definition: &Macro) -> bool {
        let key = (definition.name.clone(), definition.expansion.clone());
        if let Some(&known) = self.valid.get(&key) {
            return known;
        }
        #[cfg(test)]
        {
            self.validations += 1;
        }
        let usable = validate(definition).is_ok();
        if self.valid.len() >= MAX_REMEMBERED {
            self.valid.clear();
        }
        self.valid.insert(key, usable);
        usable
    }
}

/// A definition as the document writes it.
#[derive(Debug)]
struct Harvested {
    name: String,
    body: String,
    /// The declared argument count.
    parameters: u8,
}

impl Harvested {
    /// The engine counts the arguments in the body, as `KaTeX` does for its
    /// `macros` option, so a declared argument that the body does not use is
    /// put into a `\vphantom` in front of it: it is read and shows nothing.
    fn into_macro(self) -> Macro {
        let named = self.body.replace("##", "");
        let mut expansion = String::new();
        for n in 1..=self.parameters {
            if !named.contains(&format!("#{n}")) {
                // Writing to a `String` does not fail.
                let _ = write!(expansion, "\\vphantom{{#{n}}}");
            }
        }
        expansion.push_str(&self.body);
        Macro::new(self.name, expansion)
    }
}

/// The largest `n` of a `#n` in `body`, `##` aside.
fn highest_parameter(body: &str) -> u8 {
    body.replace("##", "")
        .split('#')
        .skip(1)
        .filter_map(|after| after.bytes().next())
        .filter(u8::is_ascii_digit)
        .map(|digit| digit - b'0')
        .max()
        .unwrap_or(0)
}

/// The command that starts a definition.
#[derive(Clone, Copy)]
enum Definer {
    /// `\newcommand`, `\renewcommand`, `\providecommand`.
    Command,
    Def,
    Operator,
    /// `\newenvironment`, `\renewenvironment`: never harvested, but what its
    /// groups define is not the document's.
    Environment,
}

/// The definitions of `text` outside comments and verbatim, in document order.
/// One pass pairs the braces, so unbalanced input stays linear.
fn harvest(text: &str) -> Vec<Harvested> {
    let mut open = Vec::new();
    let mut pairs = Vec::new();
    let mut definers = Vec::new();
    for token in (Scanner { text, at: 0 }) {
        match token {
            Token::Open(at) => open.push(at),
            // LaTeX reads nothing after the end of the document.
            Token::Command {
                name: "end", end, ..
            } if open.is_empty() && text[end..].starts_with("{document}") => {
                break;
            }
            Token::Close(at) => {
                if let Some(from) = open.pop() {
                    pairs.push((from, at));
                }
            }
            Token::Command { name, start, end } => {
                let definer = match name {
                    "newcommand" | "renewcommand" | "providecommand" => Definer::Command,
                    "def" => Definer::Def,
                    "DeclareMathOperator" => Definer::Operator,
                    "newenvironment" | "renewenvironment" => Definer::Environment,
                    _ => continue,
                };
                definers.push((definer, start, end));
            }
        }
    }
    pairs.sort_unstable();

    let mut found = Vec::new();
    // The math of the document, read only if a `\newcommand` asks.
    let mut math = None;
    // A definition inside the body of another is not one of the document's.
    let mut resume = 0;
    for (definer, start, end) in definers {
        if start < resume {
            continue;
        }
        let Some((definition, after)) = parse(text, &pairs, definer, end) else {
            resume = skipped_end(text, &pairs, definer, end).unwrap_or(resume);
            continue;
        };
        resume = after;
        // In math a `\newcommand` is local to its formula, and to take it for
        // the document's would make that formula define it a second time.
        if text[start..].starts_with("\\newcommand") {
            let regions = math.get_or_insert_with(|| {
                extract(DocKind::Latex, text, &RegionSettings::default()).closed
            });
            let before = regions.partition_point(|region| region.start <= start);
            if before > 0 && start < regions[before - 1].end {
                continue;
            }
        }
        found.push(definition);
    }
    found
}

/// How far a search for the next group or `]` of a definition goes.
const MAX_HEADER_STEPS: usize = 256;

/// The byte after a definition that is not harvested, so that nothing is taken
/// from its bodies. `None` if it does not have the shape of one.
fn skipped_end(text: &str, pairs: &[(usize, usize)], definer: Definer, at: usize) -> Option<usize> {
    let mut at = skip_blank(text, at);
    if byte(text, at) == Some(b'*') {
        at = skip_blank(text, at + 1);
    }
    let groups = match definer {
        Definer::Def => {
            at = control_sequence(text, at)?.1;
            at = find_past(text, pairs, at, b'{')?;
            1
        }
        Definer::Command | Definer::Operator => {
            at = match control_sequence(text, at) {
                Some((_, end)) => end,
                None => after_group(text, pairs, at)?,
            };
            1
        }
        Definer::Environment => {
            at = after_group(text, pairs, at)?;
            2
        }
    };
    at = skip_blank(text, at);
    while byte(text, at) == Some(b'[') {
        at = skip_blank(text, find_past(text, pairs, at + 1, b']')? + 1);
    }
    for _ in 0..groups {
        at = after_group(text, pairs, skip_blank(text, at))?;
    }
    Some(at)
}

/// The byte after the group that opens at `at`.
fn after_group(text: &str, pairs: &[(usize, usize)], at: usize) -> Option<usize> {
    if byte(text, at) != Some(b'{') {
        return None;
    }
    let pair = pairs.binary_search_by_key(&at, |&(open, _)| open).ok()?;
    Some(pairs.get(pair)?.1 + 1)
}

/// The next `wanted` byte at or after `at` that is outside groups, escapes and
/// comments, within [`MAX_HEADER_STEPS`].
fn find_past(text: &str, pairs: &[(usize, usize)], mut at: usize, wanted: u8) -> Option<usize> {
    for _ in 0..MAX_HEADER_STEPS {
        at = match byte(text, at)? {
            found if found == wanted => return Some(at),
            b'{' => after_group(text, pairs, at)?,
            b'}' => return None,
            b'\\' => control_sequence(text, at)?.1,
            b'%' => line_end(text, at),
            _ => at + 1,
        };
    }
    None
}

/// The definition whose command ends at `at`, and the byte after its body.
/// `None` for a form that is not harvested and for unbalanced braces.
fn parse(
    text: &str,
    pairs: &[(usize, usize)],
    definer: Definer,
    at: usize,
) -> Option<(Harvested, usize)> {
    let mut at = skip_blank(text, at);
    if matches!(definer, Definer::Environment) {
        return None;
    }
    let starred = !matches!(definer, Definer::Def) && byte(text, at) == Some(b'*');
    if starred {
        at = skip_blank(text, at + 1);
    }
    let braced = !matches!(definer, Definer::Def) && byte(text, at) == Some(b'{');
    if braced {
        at = skip_blank(text, at + 1);
    }
    let (name, mut at) = control_sequence(text, at)?;
    at = skip_blank(text, at);
    if braced {
        if byte(text, at) != Some(b'}') {
            return None;
        }
        at = skip_blank(text, at + 1);
    }
    let mut parameters = 0;
    if matches!(definer, Definer::Command) && byte(text, at) == Some(b'[') {
        at = skip_blank(text, at + 1);
        parameters = byte(text, at).filter(u8::is_ascii_digit)? - b'0';
        at = skip_blank(text, at + 1);
        if byte(text, at) != Some(b']') {
            return None;
        }
        // A second `[`, an optional argument's default, fails the next test.
        at = skip_blank(text, at + 1);
    }
    if byte(text, at) != Some(b'{') {
        return None;
    }
    let pair = pairs.binary_search_by_key(&at, |&(open, _)| open).ok()?;
    let close = pairs.get(pair)?.1;
    let body = without_comments(text.get(at + 1..close)?);
    let body = match definer {
        Definer::Operator if starred => format!("\\operatorname*{{{body}}}"),
        Definer::Operator => format!("\\operatorname{{{body}}}"),
        Definer::Command | Definer::Def | Definer::Environment => body,
    };
    let definition = Harvested {
        name: name.to_owned(),
        body,
        parameters,
    };
    Some((definition, close + 1))
}

/// What the harvest needs to see of a document.
enum Token<'a> {
    Open(usize),
    Close(usize),
    /// A control word: `name` has no backslash.
    Command {
        name: &'a str,
        start: usize,
        end: usize,
    },
}

/// Reads the braces and control words outside comments, `\verb` and the
/// verbatim environments.
struct Scanner<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Iterator for Scanner<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        while let Some(found) = byte(self.text, self.at) {
            let start = self.at;
            self.at += 1;
            match found {
                b'{' => return Some(Token::Open(start)),
                b'}' => return Some(Token::Close(start)),
                b'%' => self.at = line_end(self.text, self.at),
                b'\\' => {
                    if let Some(token) = self.command(start) {
                        return Some(token);
                    }
                }
                _ => {}
            }
        }
        None
    }
}

impl<'a> Scanner<'a> {
    /// Reads what follows the backslash at `start`; `None` for what yields no
    /// token.
    fn command(&mut self, start: usize) -> Option<Token<'a>> {
        let rest = self.text.get(self.at..)?;
        // `\verb@x@` is not the word `verb@x`.
        let verb = rest
            .strip_prefix("verb")
            .filter(|after| !after.starts_with(|c: char| c.is_ascii_alphabetic()));
        if let Some(after) = verb {
            self.skip_verb(after.strip_prefix('*').unwrap_or(after));
            return None;
        }
        let (_, end) = control_sequence(self.text, start)?;
        let name = self.text.get(self.at..end)?;
        self.at = end;
        if !name.starts_with(is_letter) {
            return None;
        }
        if name == "begin" && self.skip_verbatim() {
            return None;
        }
        Some(Token::Command { name, start, end })
    }

    /// Skips a `\verb` argument; `from` is the text at its delimiter.
    fn skip_verb(&mut self, from: &str) {
        let start = self.text.len() - from.len();
        let mut rest = from.chars();
        let delimiter = rest.next().filter(|&c| c != '\n' && c != '\r');
        let Some(delimiter) = delimiter else {
            self.at = start;
            return;
        };
        let inside = rest.as_str();
        let close = inside.find([delimiter, '\n', '\r']);
        self.at = match close {
            Some(close) if inside[close..].starts_with(delimiter) => {
                self.text.len() - inside.len() + close + delimiter.len_utf8()
            }
            Some(close) => self.text.len() - inside.len() + close,
            None => self.text.len(),
        };
    }

    /// After `\begin`: skips a verbatim environment, to the end of the text if
    /// it is not closed.
    fn skip_verbatim(&mut self) -> bool {
        let brace = skip_blank(self.text, self.at);
        let Some(rest) = self
            .text
            .get(brace..)
            .and_then(|rest| rest.strip_prefix('{'))
        else {
            return false;
        };
        let Some(name) = VERBATIM.iter().find(|name| {
            rest.strip_prefix(**name)
                .is_some_and(|after| after.starts_with('}'))
        }) else {
            return false;
        };
        let closer = format!("\\end{{{name}}}");
        let body = self.text.len() - rest.len() + name.len() + 1;
        self.at = self
            .text
            .get(body..)
            .and_then(|body_text| body_text.find(&closer))
            .map_or(self.text.len(), |found| body + found + closer.len());
        true
    }
}

fn byte(text: &str, at: usize) -> Option<u8> {
    text.as_bytes().get(at).copied()
}

/// `@` counts, as in `KaTeX`'s lexer and after `\makeatletter`.
fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '@'
}

/// The control sequence at `at`, with its backslash, and the byte after it.
fn control_sequence(text: &str, at: usize) -> Option<(&str, usize)> {
    let after = text.get(at..)?.strip_prefix('\\')?;
    let word = after.find(|c| !is_letter(c)).unwrap_or(after.len());
    let length = if word > 0 {
        word
    } else {
        after.chars().next()?.len_utf8()
    };
    let end = at + 1 + length;
    Some((text.get(at..end)?, end))
}

/// The line end at or after `at`, or the end of the text.
fn line_end(text: &str, at: usize) -> usize {
    text.get(at..)
        .and_then(|rest| rest.find(['\n', '\r']))
        .map_or(text.len(), |found| at + found)
}

/// The first byte at or after `at` that is not white space or in a comment.
fn skip_blank(text: &str, mut at: usize) -> usize {
    loop {
        match byte(text, at) {
            Some(b' ' | b'\t' | b'\n' | b'\r') => at += 1,
            Some(b'%') => at = line_end(text, at),
            _ => return at,
        }
    }
}

/// `body` without its comments; the line ends stay, so words do not join.
/// The engine, like `KaTeX`, counts the `#1` in `\#1` as a parameter, so a
/// `{}` parts a `\#` from a digit or `#` after it.
fn without_comments(body: &str) -> String {
    let mut kept = String::with_capacity(body.len());
    let (mut from, mut at) = (0, 0);
    while let Some(found) = byte(body, at) {
        match found {
            // Whatever follows a backslash is not a comment.
            b'\\' => {
                let hash = byte(body, at + 1) == Some(b'#');
                at += 2;
                if hash && byte(body, at).is_some_and(|b| b == b'#' || b.is_ascii_digit()) {
                    kept.push_str(&body[from..at]);
                    kept.push_str("{}");
                    from = at;
                }
            }
            b'%' => {
                kept.push_str(&body[from..at]);
                at = line_end(body, at);
                from = at;
            }
            _ => at += 1,
        }
    }
    kept.push_str(&body[from..]);
    kept
}

#[cfg(test)]
mod tests {
    use katex_complete::{CheckRequest, CompletionRequest, Engine, EngineConfig, Macro};

    use super::{Dropped, Harvester, harvest, shims};
    use crate::config::Settings;
    use crate::log::Logger;
    use crate::validate::validate;

    fn set(text: &str) -> Vec<Macro> {
        Harvester::default().macro_set(text, &Settings::default(), &Logger::default())
    }

    /// The harvested part of the set, as (name, body, arguments).
    fn found(text: &str) -> Vec<(String, String, u8)> {
        set(text)
            .split_off(shims().len())
            .into_iter()
            .map(|one| (one.name, one.expansion, one.parameters))
            .collect()
    }

    fn one(name: &str, body: &str, parameters: u8) -> Vec<(String, String, u8)> {
        vec![(name.to_owned(), body.to_owned(), parameters)]
    }

    fn engine(macros: Vec<Macro>) -> Engine {
        Engine::new(EngineConfig::default().with_macros(macros)).expect("a usable set")
    }

    fn is_valid(engine: &Engine, formula: &str) -> bool {
        engine
            .check(&CheckRequest::new(formula))
            .expect("no request macros")
            .is_valid()
    }

    #[test]
    fn the_shims_are_usable_and_swallow_their_argument() {
        for shim in shims() {
            assert_eq!(validate(&shim), Ok(()), "{}", shim.name);
        }
        assert_eq!(set(""), shims());
        let engine = engine(shims());
        for formula in [
            "x \\label{eq:a_1} y",
            "\\ref{a_1} \\eqref{a_1} \\cite{a_1}",
            "\\intertext{and so} x",
            "\\shortintertext{or} x",
        ] {
            assert!(is_valid(&engine, formula), "{formula}");
        }
    }

    #[test]
    fn each_command_form_is_harvested() {
        for command in ["newcommand", "renewcommand", "providecommand"] {
            for star in ["", "*"] {
                let text = format!("\\{command}{star}{{\\RR}}{{\\mathbb{{R}}}}");
                assert_eq!(found(&text), one("\\RR", "\\mathbb{R}", 0), "{text}");
            }
        }
        let pair = one("\\pair", "(#1, #2)", 2);
        assert_eq!(found("\\newcommand{\\pair}[2]{(#1, #2)}"), pair);
        assert_eq!(found("\\newcommand\\pair[2]{(#1, #2)}"), pair);
        assert_eq!(
            found("\\newcommand %a {\n { \\pair } [ 2 ] %b }\n {(#1, #2)}"),
            pair
        );
        assert_eq!(found("\\newcommand\\x{y}"), one("\\x", "y", 0));
        assert_eq!(found("\\def\\half{\\frac12}"), one("\\half", "\\frac12", 0));
        assert_eq!(found("\\def\\half {a}"), one("\\half", "a", 0));
    }

    #[test]
    fn math_operators_are_harvested() {
        let plain = found("\\DeclareMathOperator{\\Tr}{Tr}");
        assert_eq!(plain, one("\\Tr", "\\operatorname{Tr}", 0));
        let starred = found("\\DeclareMathOperator*{\\argmax}{arg\\,max}");
        assert_eq!(starred, one("\\argmax", "\\operatorname*{arg\\,max}", 0));
        let engine = engine(set(
            "\\DeclareMathOperator{\\Tr}{Tr}\\DeclareMathOperator*{\\am}{am}",
        ));
        assert!(is_valid(&engine, "\\Tr A + \\am_x f"));
    }

    #[test]
    fn braces_and_comments_in_a_body() {
        assert_eq!(
            found("\\newcommand{\\s}{\\{ % }\n x^{2} \\} \\%}"),
            one("\\s", "\\{ \n x^{2} \\} \\%", 0)
        );
        assert_eq!(found("\\def\\a{b\\\\%}\r\n}"), one("\\a", "b\\\\\r\n", 0));
    }

    #[test]
    fn comments_and_verbatim_hide_definitions() {
        for text in [
            "% \\def\\a{b}",
            "\\verb|\\def\\a{b}|",
            "\\verb*@\\def\\a{b}@",
            "\\begin{verbatim}\n\\def\\a{b}\n\\end{verbatim}",
            "\\begin {lstlisting}\\def\\a{b}\\end{lstlisting}",
            "\\begin{minted}{tex}\\def\\a{b}",
            "\\\\def\\a{b}",
        ] {
            assert_eq!(found(text), [], "{text}");
        }
        for text in [
            "100\\% \\def\\a{b}",
            "\\verb|{%| \\def\\a{b}",
            "\\verb|{\n\\def\\a{b}",
            "\\begin{comment}{\\end{comment}\\def\\a{b}",
            "\\begin{document}\\def\\a{b}\\end{document}",
        ] {
            assert_eq!(found(text), one("\\a", "b", 0), "{text:?}");
        }
    }

    #[test]
    fn the_forms_that_are_skipped() {
        for text in [
            "\\newcommand{\\a}[1][x]{#1}",
            "\\let\\a\\alpha",
            "\\def\\a#1{#1}",
            "\\def\\a(#1){b}",
            "\\def{\\a}{b}",
            "\\newcommand{\\a}{b",
            "\\newcommand{\\a}[x]{b}",
            "\\newcommand{\\a b}{c}",
            "\\newcommand{a}{b}",
            "\\newcommand\\a\\b",
            "\\DeclareMathOperator{\\a}",
            "\\newcommand",
            "\\def\\",
            "\\verb",
        ] {
            assert_eq!(found(text), [], "{text}");
        }
        // An unbalanced definition does not take the ones after it.
        assert_eq!(found("\\def\\a{ \\def\\b{c}"), one("\\b", "c", 0));
        // What a body defines is not a definition of the document.
        assert_eq!(harvest("\\def\\a{\\def\\b{c}}").len(), 1);
    }

    #[test]
    fn a_bad_macro_is_dropped_and_requests_still_work() {
        let text = "\\newcommand{\\phantom}{x}\n\
                    \\newcommand{\\more}[0]{#1}\n\
                    \\newcommand{\\second}[2]{#2}\n\
                    \\newcommand{\\few}[1]{#1#2}\n\
                    \\newcommand{\\RR}{\\mathbb{R}}";
        let mut harvester = Harvester::default();
        let (set, dropped) = harvester.merge(text, &Settings::default());
        let names: Vec<&str> = dropped.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names, ["\\phantom", "\\more", "\\few"]);
        assert!(dropped.iter().all(|one| one.unusable));
        assert!(set.iter().any(|one| one.name == "\\RR"));
        let engine = engine(set);
        assert!(is_valid(&engine, "x \\in \\RR"));
        let response = engine
            .complete(&CompletionRequest::new("\\R", 2))
            .expect("no request macros");
        assert!(
            response
                .candidates
                .iter()
                .any(|c| c.edit.new_text == "\\RR")
        );
    }

    #[test]
    fn a_declared_argument_that_the_body_skips_is_still_read() {
        assert_eq!(
            found("\\newcommand{\\a}[2]{#1}"),
            one("\\a", "\\vphantom{#2}#1", 2)
        );
        assert_eq!(
            found("\\newcommand{\\b}[2]{#2}"),
            one("\\b", "\\vphantom{#1}#2", 2)
        );
        assert_eq!(
            found("\\newcommand{\\c}[1]{}"),
            one("\\c", "\\vphantom{#1}", 1)
        );
        let engine = engine(set("\\newcommand{\\b}[2]{#2}"));
        assert!(is_valid(&engine, "x^2 + \\b{y}{z}^2"));
    }

    #[test]
    fn a_literal_hash_before_a_digit_is_not_a_parameter() {
        assert_eq!(found("\\def\\h{\\#1}"), one("\\h", "\\#{}1", 0));
        assert_eq!(
            found("\\newcommand{\\h}[1]{#1 \\#2 \\##1 \\\\#1}"),
            one("\\h", "#1 \\#{}2 \\#{}#1 \\\\#1", 1)
        );
        let engine = engine(set("\\def\\h{\\#1}"));
        assert!(is_valid(&engine, "\\h + x"));
    }

    #[test]
    fn a_newcommand_in_math_is_local_to_its_formula() {
        for text in [
            "$\\newcommand{\\x}{y} \\x$",
            "\\begin{equation}\\newcommand{\\x}{y}\\end{equation}",
        ] {
            assert_eq!(found(text), [], "{text}");
        }
        let after = "$a$ \\newcommand{\\x}{y} $b$";
        assert_eq!(found(after), one("\\x", "y", 0));
    }

    #[test]
    fn nothing_is_harvested_after_the_end_of_the_document() {
        let text = "\\def\\a{b}\\end{document}\n\\def\\late{c}";
        assert_eq!(found(text), one("\\a", "b", 0));
        // In a body it does not end the document.
        let text = "\\def\\bye{\\end{document}} \\def\\a{b}";
        assert!(found(text).iter().any(|(name, ..)| name == "\\a"));
    }

    #[test]
    fn definitions_inside_skipped_definitions_are_not_taken() {
        for text in [
            "\\newcommand{\\a}[1][x]{\\def\\b{c}}",
            "\\newcommand\\a[1][{]}]{\\def\\b{c}}",
            "\\def\\a#1{\\def\\b{c}}",
            "\\newenvironment{foo}{\\def\\b{c}}{}",
            "\\renewenvironment*{foo}[1][d]{x}{\\def\\b{c}}",
        ] {
            assert_eq!(found(text), [], "{text}");
            let text = format!("{text} \\def\\z{{w}}");
            assert_eq!(found(&text), one("\\z", "w", 0), "{text}");
        }
    }

    #[test]
    fn a_refused_settings_macro_does_not_hold_its_name() {
        let settings = Settings {
            macros: vec![Macro::new("\\RR", "{"), Macro::new("\\NN", "{")],
            ..Settings::default()
        };
        let (set, dropped) = Harvester::default().merge("\\def\\RR{r}", &settings);
        let mut expected = vec![Macro::new("\\RR", "r"), Macro::new("\\NN", "{")];
        expected.extend(shims());
        assert_eq!(set, expected);
        assert_eq!(dropped, []);
    }

    #[test]
    fn one_definition_for_each_name_in_order_of_precedence() {
        let settings = Settings {
            macros: vec![Macro::new("\\ref", "r"), Macro::new("\\RR", "s")],
            ..Settings::default()
        };
        let text =
            "\\def\\RR{h} \\def\\label{h} \\def\\ref{h} \\def\\NN{1} \\renewcommand{\\NN}{2}";
        let (set, dropped) = Harvester::default().merge(text, &settings);
        let mut expected = settings.macros.clone();
        expected.extend(shims().into_iter().filter(|shim| shim.name != "\\ref"));
        expected.push(Macro::new("\\NN", "1"));
        assert_eq!(set, expected);
        let taken: Vec<Dropped> = ["\\RR", "\\label", "\\ref", "\\NN"]
            .into_iter()
            .map(|name| Dropped {
                name: name.to_owned(),
                unusable: false,
            })
            .collect();
        assert_eq!(dropped, taken);
    }

    #[test]
    fn a_later_usable_definition_replaces_an_unusable_one() {
        assert_eq!(found("\\def\\a{#1} \\def\\a{b}"), one("\\a", "b", 0));
    }

    #[test]
    fn the_harvest_can_be_turned_off() {
        let settings = Settings {
            harvest_macros: false,
            ..Settings::default()
        };
        let mut harvester = Harvester::default();
        let set = harvester.macro_set("\\def\\a{b}", &settings, &Logger::default());
        assert_eq!(set, shims());
        assert_eq!(harvester.validations, 0);
    }

    #[test]
    fn the_cache_validates_each_name_and_body_once() {
        let mut harvester = Harvester::default();
        let mut run = |text: &str| {
            let set = harvester.macro_set(text, &Settings::default(), &Logger::default());
            (set, harvester.validations)
        };
        let text = "\\def\\a{b} \\def\\phantom{c}";
        let (first, asked) = run(text);
        assert_eq!(asked, 2);
        assert_eq!(run(text), (first.clone(), 2));
        assert_eq!(run("\\def\\phantom{c} more text \\def\\a{b}"), (first, 2));
        assert_eq!(run("\\def\\a{d}").1, 3);
        // The declared count is checked although the body is cached.
        let (with, _) = run("\\newcommand\\e[1]{#1}");
        let (without, _) = run("\\newcommand\\e{#1}");
        assert_eq!(with.len(), without.len() + 1);
        assert_eq!(harvester.logged.len(), 2);
    }

    #[test]
    fn a_dropped_macro_is_logged_once_by_name_only() {
        let (sender, receiver) = crossbeam_channel::unbounded();
        let mut logger = Logger::default();
        logger.connect(sender);
        let mut harvester = Harvester::default();
        let settings = Settings::default();
        for text in ["\\def\\phantom{CANARY}", "\\def\\phantom{CANARY2}"] {
            harvester.macro_set(text, &settings, &logger);
        }
        let sent: Vec<String> = receiver
            .try_iter()
            .map(|message| format!("{message:?}"))
            .collect();
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert!(sent[0].contains("phantom") && !sent[0].contains("CANARY"));
    }

    #[test]
    fn a_silent_message_does_not_hide_a_later_warning() {
        let (sender, receiver) = crossbeam_channel::unbounded();
        let mut logger = Logger::default();
        logger.connect(sender);
        let mut harvester = Harvester::default();
        for text in ["\\def\\NN{1} \\def\\NN{2}", "\\def\\NN{#1}"] {
            harvester.macro_set(text, &Settings::default(), &logger);
        }
        assert_eq!(receiver.try_iter().count(), 1);
    }

    #[test]
    fn hostile_input_is_read_without_a_panic() {
        for unit in [
            "\\newcommand{\\a}{",
            "\\def\\é{é%",
            "{\\verb é",
            "\\begin{",
            "\\def\\a é",
            "\\newcommand\\a[é",
            "\\newenvironment{é}",
            "\\#\\",
        ] {
            let text = unit.repeat(4000);
            assert!(set(&text).len() <= shims().len() + 1, "{unit}");
            for end in (0..unit.len() * 2).filter(|&end| text.is_char_boundary(end)) {
                set(&text[..end]);
            }
        }
    }
}
