//! Cutting prefix cases and the prefixes of the typing simulation
//! (`docs/rust-release-design.md`, sections 4.3 and 4.5).

use std::collections::{HashMap, HashSet};

use katex_complete::{Token, TokenKind};

use crate::case::{Class, Formula, Gold, Input, sha256, tokens};

/// The most cases one formula gives.
const PER_FORMULA: usize = 4;

/// The number of formulas from which the quotas of v1 apply in full. Below it
/// they shrink in proportion (the seed set).
const FULL_QUOTA_FORMULAS: usize = 300;

/// Commands after which a delimiter comes.
const DELIMITED: [&str; 19] = [
    "\\left", "\\right", "\\middle", "\\big", "\\Big", "\\bigg", "\\Bigg", "\\bigl", "\\Bigl",
    "\\biggl", "\\Biggl", "\\bigr", "\\Bigr", "\\biggr", "\\Biggr", "\\bigm", "\\Bigm", "\\biggm",
    "\\Biggm",
];

/// A place where a formula can be cut for a class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub class: Class,
    pub cursor: usize,
    pub target: String,
    pub gold_from: usize,
    pub depth: usize,
    pub in_script: bool,
}

/// An open group, `\left` pair or environment.
#[derive(Clone, Copy, PartialEq)]
enum Open {
    Brace,
    Left,
    Env,
}

/// The name of `\begin{name}` or `\end{name}`, whose `{` is token `at`.
struct Name {
    start: usize,
    end: usize,
    /// The index of the closing brace.
    close: usize,
}

fn env_name(source: &str, all: &[Token<'_>], at: usize) -> Option<Name> {
    let open = all.get(at).filter(|t| t.kind == TokenKind::BeginGroup)?;
    let close = at
        + all[at..]
            .iter()
            .position(|t| t.kind == TokenKind::EndGroup)?;
    let start = open.span.end as usize;
    let brace = all[close].span.start as usize;
    let name = &source[start..brace];
    let plain = |c: char| c.is_ascii_alphabetic() || c == '*';
    (!name.is_empty() && name.chars().all(plain)).then_some(Name {
        start,
        end: brace + 1,
        close,
    })
}

/// The mandatory arguments of a command, 0 for one the catalog does not know.
fn mandatory_args(name: &str) -> usize {
    katex_catalog::command(name).map_or(0, |command| {
        command
            .args
            .len()
            .saturating_sub(usize::from(command.optional_args))
    })
}

/// Every candidate cut of a formula, in the order of the formula. None has a
/// blank prefix: nothing typed yet says nothing about what comes, so no
/// producer could answer it.
#[allow(clippy::too_many_lines)] // One pass over the tokens.
pub fn candidates(source: &str) -> Vec<Candidate> {
    let all = tokens(source);
    let mut found = Vec::new();
    // The open constructs, each with whether it is a script argument.
    let mut open: Vec<(Open, bool)> = Vec::new();
    // The last token was `^` or `_`.
    let mut script = false;
    // The arguments still owed to an unbraced script command (`x^\frac12`),
    // and the depth at which they are read.
    let (mut owed, mut owed_at) = (0_usize, 0_usize);
    let mut index = 0;
    while let Some(token) = all.get(index) {
        let start = token.span.start as usize;
        let text = token.text;
        let depth = open.len();
        // This token is a script argument, or starts one.
        let argument = script || (owed > 0 && depth == owed_at);
        let in_script = argument || open.iter().any(|&(_, s)| s);
        let mut push = |class, cursor, gold_from: usize, gold_end: usize, depth, in_script| {
            if !source[..cursor].trim().is_empty() {
                found.push(Candidate {
                    class,
                    cursor,
                    target: source[gold_from..gold_end].to_owned(),
                    gold_from,
                    depth,
                    in_script,
                });
            }
        };
        let end = start + text.len();
        let word = token.kind == TokenKind::ControlWord;
        let command = word || token.kind == TokenKind::ControlSymbol;
        let name = (word && (text == "\\begin" || text == "\\end"))
            .then(|| env_name(source, &all, index + 1))
            .flatten();
        let next = all.get(index + 1);
        let next_end = next.map(|t| (t.span.start as usize, t.span.start as usize + t.text.len()));

        if word {
            // `\` and the letters typed so far; a finished word is not cut.
            for (typed, class) in [Class::P0, Class::P1, Class::P2, Class::P3]
                .into_iter()
                .enumerate()
            {
                if typed == 0 || text.len() - 1 > typed {
                    push(class, start + 1 + typed, start, end, depth, in_script);
                }
            }
        }
        // Where the closer that starts here ends.
        let closer = match (token.kind, text) {
            (TokenKind::EndGroup, _) => Some(end),
            (_, "\\right") => Some(next_end.map_or(end, |(_, e)| e)),
            (_, "\\end") => name.as_ref().map(|n| n.end),
            _ => None,
        };
        // The delimiter of a `\right` is part of that closer.
        let of_right = index > 0 && all[index - 1].text == "\\right";
        if let Some(closer_end) = closer {
            push(Class::Close, start, start, closer_end, depth, in_script);
        } else if depth > 0 && !of_right {
            push(Class::NoClose, start, start, end, depth, in_script);
        }
        if command && closer.is_none() && token.kind != TokenKind::ControlSpace {
            push(Class::Cmd, start, start, end, depth, in_script);
        }
        if token.kind == TokenKind::Char {
            push(Class::Char, start, start, end, depth, in_script);
        }
        if matches!(token.kind, TokenKind::Sup | TokenKind::Sub) {
            if let Some((from, to)) = next_end {
                push(Class::Script, end, from, to, depth, true);
            }
        }
        if word && DELIMITED.contains(&text) {
            if let Some((from, to)) = next_end {
                // After `\left` the pair is open; before `\right`'s delimiter
                // it still is.
                let depth = depth + usize::from(text == "\\left");
                push(Class::Delim, from, from, to, depth, in_script);
            }
        }

        if let Some(name) = name {
            if text == "\\begin" {
                for (typed, class) in [Class::Env0, Class::Env1, Class::Env2]
                    .into_iter()
                    .enumerate()
                {
                    // The name, its `}` left aside, must be unfinished.
                    if name.start + typed < name.end - 1 {
                        push(
                            class,
                            name.start + typed,
                            name.start,
                            name.end,
                            depth,
                            in_script,
                        );
                    }
                }
                open.push((Open::Env, argument));
            } else {
                push(
                    Class::End,
                    name.start,
                    name.start,
                    name.end,
                    depth,
                    in_script,
                );
                pop(&mut open, Open::Env);
            }
            // The braces and the name are not cut as groups or characters.
            index = name.close + 1;
            script = false;
            continue;
        }
        if argument {
            let own = if word { mandatory_args(text) } else { 0 };
            if script {
                (owed, owed_at) = (own, depth);
            } else {
                owed = owed - 1 + own;
            }
        }
        match (token.kind, text) {
            (TokenKind::BeginGroup, _) => open.push((Open::Brace, argument)),
            (TokenKind::EndGroup, _) => pop(&mut open, Open::Brace),
            (_, "\\left") => open.push((Open::Left, argument)),
            _ => {}
        }
        // The pair stays open until the delimiter of its `\right` is read.
        if of_right {
            pop(&mut open, Open::Left);
        }
        script = matches!(token.kind, TokenKind::Sup | TokenKind::Sub);
        index += 1;
    }
    found
}

fn pop(open: &mut Vec<(Open, bool)>, kind: Open) {
    if open.last().is_some_and(|&(last, _)| last == kind) {
        open.pop();
    }
}

fn order_key(salt: &str, id: &str, cursor: usize) -> [u8; 32] {
    sha256(format!("{salt}{id}\0{cursor}").as_bytes())
}

/// The quota of a class for a set of `formulas` formulas.
fn quota(class: Class, formulas: usize) -> usize {
    (class.quota() * formulas.min(FULL_QUOTA_FORMULAS)).div_ceil(FULL_QUOTA_FORMULAS)
}

/// The classes in the order they are filled: the smallest supply first, ties
/// by name.
pub fn fill_order(supply: &HashMap<Class, usize>) -> Vec<Class> {
    let mut order = Class::ALL.to_vec();
    order.sort_by_key(|class| (supply.get(class).copied().unwrap_or(0), class.name()));
    order
}

/// The cases of the set, and per class its supply and its cases.
pub struct Cut {
    /// Sorted by id, row for row with `gold`.
    pub inputs: Vec<Input>,
    pub gold: Vec<Gold>,
    /// In the fill order: the class, its supply and the cases taken.
    pub counts: Vec<(Class, usize, usize)>,
}

fn input(number: String, formula: &Formula, cursor: usize) -> Input {
    Input {
        id: number,
        prefix: formula.source[..cursor].to_owned(),
        display: formula.display,
        // The typing case: the set asks as an editor does on a keystroke.
        trigger: "automatic".to_owned(),
    }
}

/// Fills the classes and numbers the cases. The result does not depend on the
/// order of the formulas.
pub fn cut(formulas: &[Formula]) -> Cut {
    let mut supply: HashMap<Class, usize> = HashMap::new();
    let mut pool: HashMap<Class, Vec<([u8; 32], usize, Candidate)>> = HashMap::new();
    for (index, formula) in formulas.iter().enumerate() {
        for candidate in candidates(&formula.source) {
            let key = order_key("", &formula.id, candidate.cursor);
            *supply.entry(candidate.class).or_default() += 1;
            pool.entry(candidate.class)
                .or_default()
                .push((key, index, candidate));
        }
    }
    let mut taken: HashSet<(usize, usize)> = HashSet::new();
    let mut of_formula = vec![0_usize; formulas.len()];
    let mut chosen = Vec::new();
    let mut counts = Vec::new();
    for class in fill_order(&supply) {
        let mut list = pool.remove(&class).unwrap_or_default();
        list.sort_by_key(|&(key, ..)| key);
        let quota = quota(class, formulas.len());
        let mut used = HashSet::new();
        for (_, index, candidate) in list {
            if used.len() == quota {
                break;
            }
            if of_formula[index] < PER_FORMULA
                && !used.contains(&index)
                && taken.insert((index, candidate.cursor))
            {
                used.insert(index);
                of_formula[index] += 1;
                chosen.push((index, candidate));
            }
        }
        counts.push((class, supply.get(&class).copied().unwrap_or(0), used.len()));
    }
    // Another hash than the fill's, so that an id says nothing about a class.
    chosen.sort_by_cached_key(|(index, c)| order_key("id\0", &formulas[*index].id, c.cursor));
    let mut inputs = Vec::new();
    let mut gold = Vec::new();
    for (number, (index, candidate)) in chosen.into_iter().enumerate() {
        let formula = &formulas[index];
        let id = format!("c-{:05}", number + 1);
        inputs.push(input(id.clone(), formula, candidate.cursor));
        gold.push(Gold {
            id,
            formula: formula.id.clone(),
            class: candidate.class,
            cursor: candidate.cursor,
            target: candidate.target,
            gold_from: candidate.gold_from,
            depth: candidate.depth,
            in_script: candidate.in_script,
        });
    }
    Cut {
        inputs,
        gold,
        counts,
    }
}

/// One prefix of the typing simulation.
pub struct SimPoint {
    pub input: Input,
    /// The index of the formula.
    #[allow(dead_code)] // For `simulate`.
    pub formula: usize,
    #[allow(dead_code)] // For `simulate`.
    pub cursor: usize,
}

/// The id of prefix `number` of `total`, padded so that ids sort as numbers.
fn sim_id(number: usize, total: usize) -> String {
    let width = total.to_string().len().max(6);
    format!("s-{number:0width$}")
}

/// Every prefix of the `test` formulas, one per character boundary (the empty
/// one and the whole formula included), sorted by id. The formulas must have
/// been through [`assign_units`](crate::case::assign_units).
pub fn sim_points(formulas: &[Formula]) -> Vec<SimPoint> {
    let mut places: Vec<([u8; 32], usize, usize)> = Vec::new();
    for (index, formula) in formulas.iter().enumerate() {
        if formula.split != "test" {
            continue;
        }
        let ends = formula.source.char_indices().map(|(at, _)| at);
        for cursor in ends.chain([formula.source.len()]) {
            places.push((order_key("sim\0", &formula.id, cursor), index, cursor));
        }
    }
    places.sort_unstable();
    let total = places.len();
    places
        .into_iter()
        .enumerate()
        .map(|(number, (_, formula, cursor))| SimPoint {
            input: input(sim_id(number + 1, total), &formulas[formula], cursor),
            formula,
            cursor,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use super::{Candidate, candidates, cut, fill_order, quota, sim_id, sim_points};
    use crate::case::{Class, Formula, assign_units, read_formulas};

    /// The candidates of a class as `prefix|target`, with `gold_from` checked
    /// against the source.
    fn cuts(source: &str, class: Class) -> Vec<String> {
        candidates(source)
            .into_iter()
            .filter(|c| c.class == class)
            .map(|c| {
                assert!(source[c.gold_from..].starts_with(&c.target), "{c:?}");
                format!("{}|{}", &source[..c.cursor], c.target)
            })
            .collect()
    }

    fn formula(id: &str, source: &str) -> Formula {
        Formula {
            id: id.to_owned(),
            source: source.to_owned(),
            ..Formula::default()
        }
    }

    fn seed() -> Vec<Formula> {
        let file = include_str!("../../../fixtures/eval/seed/formulas.jsonl");
        read_formulas(file.as_bytes()).unwrap()
    }

    #[test]
    fn command_prefixes_stop_before_the_word_ends() {
        let source = "a \\frac12 \\pi \\,";
        assert_eq!(
            cuts(source, Class::P0),
            ["a \\|\\frac", "a \\frac12 \\|\\pi"]
        );
        assert_eq!(
            cuts(source, Class::P1),
            ["a \\f|\\frac", "a \\frac12 \\p|\\pi"]
        );
        assert_eq!(cuts(source, Class::P2), ["a \\fr|\\frac"]);
        // Only words longer than three letters.
        assert_eq!(cuts(source, Class::P3), ["a \\fra|\\frac"]);
    }

    #[test]
    fn environment_names_are_cut_inside_their_braces() {
        let source = "\\begin{cases} x \\end{cases}";
        assert_eq!(cuts(source, Class::Env0), ["\\begin{|cases}"]);
        assert_eq!(cuts(source, Class::Env1), ["\\begin{c|cases}"]);
        assert_eq!(cuts(source, Class::Env2), ["\\begin{ca|cases}"]);
        assert_eq!(cuts(source, Class::End), ["\\begin{cases} x \\end{|cases}"]);
        // A finished name is not cut.
        assert_eq!(cuts("\\begin{CD}\\end{CD}", Class::Env2), [""; 0]);
        // Nothing else is cut inside the braces of a name.
        assert_eq!(cuts(source, Class::Char), ["\\begin{cases} |x"]);
        assert_eq!(
            cuts(source, Class::Close),
            ["\\begin{cases} x |\\end{cases}"]
        );
    }

    #[test]
    fn closers_and_their_negatives() {
        let source = "\\left( {a} \\right) b";
        assert_eq!(
            cuts(source, Class::Close),
            ["\\left( {a|}", "\\left( {a} |\\right)"]
        );
        // Inside an open construct, before anything but a closer or its
        // delimiter; never outside one.
        assert_eq!(
            cuts(source, Class::NoClose),
            ["\\left|(", "\\left( |{", "\\left( {|a"]
        );
    }

    #[test]
    fn scripts_delimiters_commands_and_characters() {
        let source = "x^ 2_{i} \\bigl[ \\alpha \\}";
        assert_eq!(cuts(source, Class::Script), ["x^|2", "x^ 2_|{"]);
        assert_eq!(cuts(source, Class::Delim), ["x^ 2_{i} \\bigl|["]);
        assert_eq!(
            cuts(source, Class::Cmd),
            [
                "x^ 2_{i} |\\bigl",
                "x^ 2_{i} \\bigl[ |\\alpha",
                "x^ 2_{i} \\bigl[ \\alpha |\\}"
            ]
        );
        assert_eq!(
            cuts(source, Class::Char),
            ["x^ |2", "x^ 2_{|i", "x^ 2_{i} \\bigl|["]
        );
    }

    #[test]
    fn depth_and_script_tags() {
        let found = candidates("e^{\\frac{a}{2}} + b_c");
        let tags = |target: &str| {
            let c: &Candidate = found
                .iter()
                .find(|c| c.class == Class::Char && c.target == target)
                .unwrap();
            (c.depth, c.in_script)
        };
        assert_eq!(tags("a"), (2, true));
        assert_eq!(tags("+"), (0, false));
        assert_eq!(tags("b"), (0, false));
        assert_eq!(tags("c"), (0, true));
    }

    #[test]
    fn no_cut_has_a_blank_prefix() {
        for source in ["\\pi + 1", " x", "{a}", "x^2"] {
            for c in candidates(source) {
                assert!(!source[..c.cursor].trim().is_empty(), "{source} {c:?}");
            }
        }
    }

    #[test]
    fn the_delimiter_of_right_is_inside_its_pair_for_every_class() {
        let source = "\\left( x \\right\\Vert y";
        let at = source.find("\\Vert").unwrap();
        let found = candidates(source);
        let here: Vec<&Candidate> = found.iter().filter(|c| c.gold_from == at).collect();
        assert!(here.iter().any(|c| c.class == Class::Delim));
        assert!(here.iter().any(|c| c.class == Class::Cmd));
        assert!(here.iter().all(|c| c.depth == 1), "{here:?}");
        let after = found.iter().find(|c| c.target == "y").unwrap();
        assert_eq!(after.depth, 0);
    }

    #[test]
    fn arguments_of_an_unbraced_script_command_are_in_the_script() {
        let tags = |source: &str| -> Vec<(String, bool)> {
            candidates(source)
                .into_iter()
                .filter(|c| c.class == Class::Char)
                .map(|c| (c.target, c.in_script))
                .collect()
        };
        let expected = |all: &[(&str, bool)]| -> Vec<(String, bool)> {
            all.iter().map(|&(t, s)| (t.to_owned(), s)).collect()
        };
        assert_eq!(
            tags("x^\\frac12 3"),
            expected(&[("1", true), ("2", true), ("3", false)])
        );
        assert_eq!(
            tags("x_\\frac{a}\\sqrt b c"),
            expected(&[("a", true), ("b", true), ("c", false)])
        );
    }

    #[test]
    fn sim_ids_sort_as_numbers_past_a_million() {
        assert_eq!(sim_id(1, 7_924), "s-000001");
        assert!(sim_id(100_001, 1_000_000) < sim_id(1_000_000, 1_000_000));
    }

    #[test]
    fn multi_byte_text_is_cut_on_character_boundaries() {
        let source = "\\text{é√} λ^θ \\pi";
        assert_eq!(
            cuts(source, Class::Char),
            [
                "\\text{|é",
                "\\text{é|√",
                "\\text{é√} |λ",
                "\\text{é√} λ^|θ"
            ]
        );
        assert_eq!(cuts(source, Class::Script), ["\\text{é√} λ^|θ"]);
        let mut formulas = [formula("a", source)];
        // The simulation wants a test formula.
        assign_units(&mut formulas);
        formulas[0].split = "test".to_owned();
        let points = sim_points(&formulas);
        assert_eq!(points.len(), source.chars().count() + 1);
        for point in points {
            assert_eq!(point.input.prefix, source[..point.cursor]);
        }
        // The producer contract: a `dev` formula is not simulated.
        formulas[0].split = "dev".to_owned();
        assert!(sim_points(&formulas).is_empty());
    }

    #[test]
    fn classes_are_filled_from_the_smallest_supply_and_ties_by_name() {
        let supply = HashMap::from([(Class::Cmd, 2), (Class::Char, 2), (Class::P0, 9)]);
        let order = fill_order(&supply);
        // The empty classes come first, by name.
        assert_eq!(order[0], Class::Close);
        assert_eq!(order[11..], [Class::Char, Class::Cmd, Class::P0]);
        // One formula, one case a class and four in all; a position once. The
        // supplies are P0, P1 and CMD 1 each and CHAR 0, so the order is by
        // name and `x\pi` gives CMD, P0 and P1.
        let one = cut(&[formula("a", "x\\pi")]);
        let classes: Vec<Class> = one
            .counts
            .iter()
            .filter(|&&(_, _, taken)| taken > 0)
            .map(|&(class, ..)| class)
            .collect();
        assert_eq!(classes, [Class::Cmd, Class::P0, Class::P1]);
        // `y` is the only CHAR and the only SCRIPT position: CHAR is filled
        // first by name and SCRIPT, at the same cursor after `^`, gets nothing.
        let shared = cut(&[formula("a", "x^y")]);
        assert_eq!(shared.gold.len(), 1);
        assert_eq!(shared.gold[0].class, Class::Char);
    }

    #[test]
    fn quotas_shrink_below_three_hundred_formulas() {
        assert_eq!(Class::ALL.iter().map(|c| c.quota()).sum::<usize>(), 730);
        for class in Class::ALL {
            assert_eq!(quota(class, 300), class.quota());
            assert_eq!(quota(class, 5_000), class.quota());
            assert_eq!(quota(class, 150), class.quota().div_ceil(2));
        }
    }

    #[test]
    fn the_seed_set_fills_every_class_within_its_limits() {
        let mut formulas = seed();
        assign_units(&mut formulas);
        let result = cut(&formulas);
        let mut per_class: HashMap<(Class, &str), usize> = HashMap::new();
        let mut per_formula: HashMap<&str, usize> = HashMap::new();
        let mut positions = HashSet::new();
        for (input, gold) in result.inputs.iter().zip(&result.gold) {
            assert_eq!(input.id, gold.id);
            *per_class.entry((gold.class, &gold.formula)).or_default() += 1;
            *per_formula.entry(&gold.formula).or_default() += 1;
            assert!(positions.insert((&gold.formula, gold.cursor)));
        }
        assert!(per_class.values().all(|&n| n == 1));
        assert!(per_formula.values().all(|&n| n <= 4));
        for (class, supply, taken) in &result.counts {
            assert!(*taken > 0 && taken <= supply, "{}", class.name());
            assert!(*taken <= quota(*class, formulas.len()), "{}", class.name());
        }
        let ids: Vec<&str> = result.inputs.iter().map(|i| i.id.as_str()).collect();
        assert!(ids.is_sorted());
        // The order of the formulas does not matter.
        formulas.reverse();
        let again = cut(&formulas);
        assert_eq!((again.inputs, again.gold), (result.inputs, result.gold));
    }

    #[test]
    fn the_seed_file_states_the_units_and_splits_of_the_code() {
        let written = seed();
        let mut computed = written.clone();
        assign_units(&mut computed);
        for (a, b) in written.iter().zip(&computed) {
            assert_eq!((&a.unit, &a.split), (&b.unit, &b.split), "{}", a.id);
        }
        assert!(computed.iter().any(|f| f.split == "dev"));
        assert!(computed.iter().any(|f| f.split == "test"));
    }
}
