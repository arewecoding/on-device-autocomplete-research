//! The validator that every candidate passes (design section 8).
//!
//! A candidate is a replacement of a range of the source by a new text. It is
//! judged by a [`GrammarState`] that has read the source up to where the
//! replaced range of the context starts:
//!
//! 1. the state reads the new text;
//! 2. it then reads what follows the range no worse than a state that reads it
//!    with the range deleted;
//! 3. a shape that writes its own closer or scripts gives way to its smaller
//!    shape where that one reads more of what follows.
//!
//! A word under the cursor that opens a construct closed later, such as the
//! `\left` of `\le‸ft( x \right)`, adds a fourth rule: the candidate must
//! read through that closer (design section 15, "Decided after wave 3"), or,
//! where the source cannot be read up to it, write the same opener. A word
//! that closes an open construct, as in `\rig‸ht)`, must be written again, a
//! `\limits` that follows must still be taken, and a lone `\` whose brace has
//! no partner is left alone.
//!
//! One rule stands above step 2: where the source as it stands reads without
//! error to its end, closers allowed, every candidate must too. Only where it
//! does not is a candidate compared with the source without the range. The
//! rules for the word are kept where the source reads, and refuse some
//! candidates sooner.
//!
//! A range that starts inside a word, as a selection or a provider's range may,
//! is judged from the start of that word, which is lexed with the new text. So
//! is one that starts before the combining marks of a character.
//!
//! In step 3 a closer that follows and that nothing open waits for is taken to
//! be the one that the larger shape would write again, even where an error
//! before it keeps either shape from reaching it.
//!
//! One [`Validator`] serves a request. It reads the baseline once, as far as
//! some candidate needs it, and a candidate is read only until its state is
//! the baseline's again: from there on the two read alike. So do two states
//! that differ only in the expansions counted, far from the budget, once the
//! baseline is read to its end. Candidates that leave equal states are read
//! once, and those that differ only in the names of open environments are read
//! once up to the next `\end`, or, where they differ in their rules too, up to
//! the next token that asks for the environment. A validator for another
//! range, which a proposal may have, does not read the whole source again.
//!
//! Ordering and the lazy cut at `max_candidates` are the caller's.

use std::borrow::Cow;
use std::cell::{Cell, OnceCell, RefCell};
use std::sync::LazyLock;

use super::types::{CompletionContext, Proposal};
use crate::grammar::view::{Alike, Position, reads_the_environment};
use crate::grammar::{DenySet, GrammarState};
use crate::{CandidateSource, CmdId, Span, Terminal, Token, TokenKind, next_token};

/// The most tokens read of what follows the replaced range, for a new text that
/// opens and closes nothing. See [`window`].
const WINDOW: usize = 64;

/// What a model may not propose.
static MODEL_DENY: LazyLock<DenySet> = LazyLock::new(DenySet::default);

/// Which of two shapes of a candidate to offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Larger,
    Smaller,
}

/// Judges the candidates of one request. All offsets are bytes.
#[derive(Debug)]
// Each flag says something of its own.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Validator<'a> {
    site: Site<'a>,
    /// The tokens of what follows the range, as far as any walk has come: one
    /// lexing serves them all.
    rest: Rest<'a>,
    /// What candidates are compared with, read as far as some walk needs it.
    baseline: OnceCell<RefCell<Baseline>>,
    /// Whether nothing before the range was refused.
    clean: bool,
    /// Whether the range starts inside a token, so that the validator starts at
    /// that token and has read what stands before it itself.
    moved: bool,
    /// Whether the source as it stands reads without error to its end.
    reads: OnceCell<bool>,
    /// The expansions that reading the whole source counts, where it reads and
    /// that is known. It is the same for every range.
    total: OnceCell<u16>,
    /// The validators of the other ranges that proposals have had.
    others: RefCell<Vec<(Span, Validator<'a>)>>,
    /// The candidates' way through what follows, one for each state that a new
    /// text leaves, by the key that [`key`](Self::key) gives.
    walks: RefCell<Vec<(GrammarState, Walk)>>,
    /// Whether what follows has a `%`, which a state in a URL lexes otherwise
    /// than the shared tokens have it: such a state is read in step.
    percent: bool,
    /// Whether what follows calls no macro and defines none, so that no
    /// opener or closer is read that is not written there.
    plain: bool,
    /// What [`Site::closer_of_the_word`] gives, once it is asked for.
    closer: OnceCell<Option<Closer<'a>>>,
    /// The closers of what follows that have no opener there.
    unmatched: OnceCell<Vec<Unmatched<'a>>>,
    /// What [`Site::closing_word`] gives.
    closing: OnceCell<Option<&'a str>>,
    /// What [`Site::limits_end`] gives, and how many tokens of what follows
    /// that is.
    limits: OnceCell<Option<(usize, usize)>>,
    /// What [`Site::splits_a_brace`] gives.
    split: OnceCell<bool>,
    /// The index of the first `\end` of what follows, or `usize::MAX`.
    first_end: OnceCell<usize>,
    /// How many tokens of what follows have been looked at for one that
    /// [`reads_the_environment`], and whether that one is it.
    asked: Cell<(usize, bool)>,
}

impl<'a> Validator<'a> {
    /// For candidates that replace `replace`. `state` has read
    /// `source[..replace.start]`. `None` if that is not a range of `source`.
    pub(crate) fn new(state: &'a GrammarState, source: &'a str, replace: Span) -> Option<Self> {
        Self::after(state, source, replace.start, replace)
    }

    /// [`new`](Self::new) for a `state` that has read `source[..at]`, where the
    /// range starts at `at` or later.
    fn after(state: &'a GrammarState, source: &'a str, at: u32, replace: Span) -> Option<Self> {
        let mut site = Site::new(state, source, at, replace)?;
        let moved = site.rewind_to_token();
        let rest = &source[site.end..];
        // `\gdef` and `\futurelet` define too.
        let defines = ["def", "let", "command"]
            .iter()
            .any(|word| rest.contains(word));
        Some(Self {
            rest: Rest::new(source, site.end),
            baseline: OnceCell::new(),
            clean: moved.unwrap_or(true),
            moved: moved.is_some(),
            reads: OnceCell::new(),
            total: OnceCell::new(),
            others: RefCell::default(),
            walks: RefCell::default(),
            percent: has_percent(rest),
            plain: !defines && site.state.macros_unused_in(rest),
            closer: OnceCell::new(),
            unmatched: OnceCell::new(),
            closing: OnceCell::new(),
            limits: OnceCell::new(),
            split: OnceCell::new(),
            first_end: OnceCell::new(),
            asked: Cell::default(),
            site,
        })
    }

    /// Says whether nothing of the source before the range was refused. A
    /// validator takes it that nothing was, unless told otherwise.
    pub(crate) fn with_prefix(mut self, clean: bool) -> Self {
        if !self.moved {
            self.clean = clean;
        }
        self
    }

    /// Whether the source as it stands reads without error to its end. Then a
    /// candidate must too (design section 15, "Never break a formula that
    /// reads").
    fn reads(&self) -> bool {
        self.baseline();
        self.reads.get() == Some(&true)
    }

    /// What the walks compare with: the source as it stands where that reads
    /// to its end and has a token end where the range ends, or only space from
    /// there to one, and the source with the range deleted otherwise. Finds out which of the two it is,
    /// unless that is known from the validator of another range.
    fn baseline(&self) -> &RefCell<Baseline> {
        self.baseline.get_or_init(|| {
            let asked = self.clean && self.reads.get() != Some(&false);
            let original = asked.then(|| self.site.original()).flatten();
            let mut shared = None;
            // The reading of a source that does not read.
            let mut broken = None;
            let reads = original.is_some_and(|(state, at)| {
                let known = self.reads.get() == Some(&true);
                if let Some(spaces) = self.site.spaces_to(at) {
                    let mut baseline = Baseline::new(state.clone(), spaces);
                    baseline.original = true;
                    if known {
                        // Read as far as some walk needs it.
                        baseline.total = self.total.get().copied();
                        shared = Some(baseline);
                        return true;
                    }
                    baseline.read_to(&self.rest, usize::MAX, self.percent);
                    if !baseline.diverged {
                        let reads = !baseline.refused;
                        if reads {
                            let _ = self.total.set(baseline.state.expansions());
                            shared = Some(baseline);
                        } else {
                            broken = Some(Box::new(baseline));
                        }
                        return reads;
                    }
                }
                known || reads_to(&state, self.site.source, at)
            });
            let _ = self.reads.set(reads);
            RefCell::new(shared.unwrap_or_else(|| {
                let mut without = Baseline::new(self.site.without(), 0);
                without.ahead = broken;
                without
            }))
        })
    }

    /// Whether `new_text` may replace the range (steps 1 and 2).
    pub(crate) fn accepts(&self, new_text: &str) -> bool {
        self.site
            .read(new_text, |_| true)
            .is_some_and(|applied| self.holds(&applied, new_text, window(new_text)))
    }

    /// `false` only if no new text that starts with the command `id`, and
    /// then ends its name, passes step 1. It copies and lexes nothing.
    pub(crate) fn may_start(&self, id: CmdId) -> bool {
        let site = &self.site;
        // A `\verb` is read differently with what follows it, and a range that
        // starts inside a word does not start with the name.
        site.at != site.start
            || id.command().name == "\\verb"
            || site.state.permits(Terminal::Command(id))
    }

    /// Which of a shape and its smaller shape to offer (step 3), if either.
    pub(crate) fn choose_shape(&self, larger: &str, smaller: &str) -> Option<Shape> {
        let small = self.site.read(smaller, |_| true);
        let large = self.site.read(larger, |_| true);
        // One length for both, or their reaches could not be compared.
        let window = window(larger).max(window(smaller));
        let Some(large) = large.filter(|large| self.holds(large, larger, window)) else {
            // The next shape in turn.
            return small
                .filter(|small| self.holds(small, smaller, window))
                .map(|_| Shape::Smaller);
        };
        let Some(small) = small else {
            return Some(Shape::Larger);
        };
        let reached = self.reach(&large, window).0;
        let written = written_closer(larger, smaller);
        if let Some((kind, name)) = written {
            // A closer that waits for what the larger shape opens and closes
            // again. The larger is not offered before it, whether or not an
            // error keeps both from reaching it.
            let outer = self.unclaimed(kind);
            if let Some(outer) = outer.filter(|o| reached < o.through.min(window)) {
                if !self.holds(&small, smaller, window) {
                    return None;
                }
                let through = outer.through.min(window);
                let reach = self.reach(&small, through).0;
                let broken_before = reach <= outer.index && outer.name == name;
                return (reach >= through || broken_before).then_some(Shape::Smaller);
            }
        }
        // The first token that the smaller shape, which leaves its construct
        // open, can never read.
        let barrier = written.and_then(|(kind, _)| self.barrier(kind, &small));
        if barrier.is_some_and(|b| b <= reached) {
            return Some(Shape::Larger);
        }
        let through = self
            .unmatched()
            .iter()
            .find(|u| matches!(u.kind, Kind::Right | Kind::End))
            .filter(|u| u.index < window)
            .map_or(0, |u| u.through);
        // No further than decides: past the larger shape's reach, and through
        // the closer.
        let mut enough = (reached.saturating_add(1)).max(through).min(window);
        let barred = barrier.is_some_and(|b| b < through);
        if barred {
            enough = reached.saturating_add(1).min(window);
        }
        let reach = self.reach(&small, enough).0;
        if reach <= reached {
            return Some(Shape::Larger);
        }
        (!barred && reach >= through && self.holds(&small, smaller, window))
            .then_some(Shape::Smaller)
    }

    /// The source that the range is one of.
    pub(crate) fn source(&self) -> &'a str {
        self.site.source
    }

    /// Whether no token of what follows the range is refused from `state`,
    /// which has read a new text.
    pub(crate) fn reads_all(&self, state: &GrammarState) -> bool {
        let Some(index) = self.advance(state, usize::MAX) else {
            return !self.site.reach_in_step(state, usize::MAX).1;
        };
        // A walk that has come to the reading of a source that reads goes on
        // to the end, which is then not read again.
        if self.walks.borrow()[index].1.converged {
            let reads = self.reads();
            if reads && self.baseline().borrow().original {
                return true;
            }
        }
        !self.reach(state, usize::MAX).1
    }
    /// Whether a provider's proposal may be offered (section 8.1). The checks
    /// that need ranking are not made. `context` is the one this validator was
    /// made for.
    pub(crate) fn accepts_proposal(
        &self,
        context: &CompletionContext<'a>,
        proposal: &Proposal,
    ) -> bool {
        let source = context.source;
        let start = proposal.replace.start as usize;
        let end = proposal.replace.end as usize;
        let text = proposal.new_text.as_str();
        if !(start <= context.cursor && context.cursor <= end) {
            return false;
        }
        let mut others = self.others.borrow_mut();
        let check = if proposal.replace == context.replace {
            self
        } else {
            let known = others
                .iter()
                .position(|(range, _)| *range == proposal.replace);
            let index = match known {
                Some(index) => index,
                // This refuses a range that starts before the context's, or
                // splits a character.
                None => match self.of_range(context, proposal.replace) {
                    Some(other) => {
                        others.push((proposal.replace, other));
                        others.len() - 1
                    }
                    None => return false,
                },
            };
            &others[index].1
        };
        let Some(typed) = source.get(start..context.cursor) else {
            return false;
        };
        let stops_inside = proposal.tab_stops.iter().all(|stop| {
            text.get(stop.range.start as usize..stop.range.end as usize)
                .is_some()
        });
        let guessed = matches!(
            proposal.source,
            CandidateSource::Memory | CandidateSource::Model
        );
        if !stops_inside || guessed && !text.starts_with(typed) {
            return false;
        }
        let model = proposal.source == CandidateSource::Model;
        check
            .site
            .read(text, |terminal| {
                let blocked =
                    matches!(terminal, Terminal::Command(id) if id.command().blocked.is_some());
                !(blocked || model && denied(terminal))
            })
            .is_some_and(|applied| check.holds(&applied, text, window(text)))
    }

    /// A validator for another range than this one's. What is true of the
    /// source as a whole is not found out again.
    fn of_range(&self, context: &CompletionContext<'a>, replace: Span) -> Option<Self> {
        let at = context.replace.start;
        let mut other = Validator::after(context.state, context.source, at, replace)?;
        let reads = self.reads();
        other.reads = OnceCell::from(reads);
        if let Some(&total) = self.total.get() {
            other.total = OnceCell::from(total);
        }
        Some(other)
    }

    /// Step 2 and the rules for the word: the candidate, whose new text left
    /// `applied`, refuses nothing of what follows before the baseline does,
    /// and keeps what the word under the cursor stands in.
    fn holds(&self, applied: &GrammarState, new_text: &str, window: usize) -> bool {
        if !self.fits(applied, new_text) {
            return false;
        }
        // A source that reads is read to its end.
        if self.reads() {
            return self.reads_all(applied);
        }
        self.holds_shared(applied, window)
            .unwrap_or_else(|| self.site.keeps_in_step(applied, window))
    }

    /// [`holds`](Self::holds) by the shared tokens, or `None` where they are
    /// not the ones that a state would lex.
    fn holds_shared(&self, applied: &GrammarState, window: usize) -> Option<bool> {
        let index = self.walk(applied);
        let mut walks = self.walks.borrow_mut();
        let mut baseline = self.baseline().borrow_mut();
        loop {
            self.join(&mut walks, index);
            let walk = &mut walks[index].1;
            if walk.converged || walk.count >= window {
                break;
            }
            baseline.read_to(&self.rest, walk.count, self.percent);
            if baseline.is_at(walk.count, &walk.state) {
                walk.converged = true;
                break;
            }
            // The baseline refuses it too, or nothing is left.
            let read = baseline.read_to(&self.rest, walk.count + 1, self.percent);
            if baseline.diverged {
                return None;
            }
            if read <= walk.count {
                break;
            }
            if !walk.step(&self.rest, self.percent)? {
                return Some(false);
            }
        }
        (!baseline.diverged).then_some(true)
    }

    /// How many tokens of what follows `applied` reads before it refuses one,
    /// at most `target`, and whether it refused one before that.
    fn reach(&self, applied: &GrammarState, target: usize) -> (usize, bool) {
        self.reach_shared(applied, target)
            .unwrap_or_else(|| self.site.reach_in_step(applied, target))
    }

    fn reach_shared(&self, applied: &GrammarState, target: usize) -> Option<(usize, bool)> {
        let index = self.advance(applied, target)?;
        let walks = self.walks.borrow();
        let walk = &walks[index].1;
        if walk.converged {
            // From here on it reads as the baseline does.
            let mut baseline = self.baseline().borrow_mut();
            let reach = baseline.read_to(&self.rest, target, self.percent);
            return (!baseline.diverged).then_some((reach, reach < target && baseline.refused));
        }
        Some((walk.count.min(target), walk.refused && walk.count < target))
    }

    /// Takes the walk from `applied` to `target`, or to where it ends or
    /// converges, and gives its index. `None` where the shared tokens are not
    /// the ones that a state would lex.
    fn advance(&self, applied: &GrammarState, target: usize) -> Option<usize> {
        let index = self.walk(applied);
        let mut walks = self.walks.borrow_mut();
        loop {
            self.join(&mut walks, index);
            let walk = &mut walks[index].1;
            if walk.converged || walk.count >= target {
                break;
            }
            if is_checkpoint(walk.count) {
                let mut baseline = self.baseline().borrow_mut();
                baseline.read_to(&self.rest, walk.count, self.percent);
                if baseline.is_at(walk.count, &walk.state) {
                    walk.converged = true;
                    break;
                }
            }
            if !walk.step(&self.rest, self.percent)? {
                break;
            }
        }
        Some(index)
    }

    /// The walk from `applied`, or from a state that reads all that follows as
    /// it does.
    fn walk(&self, applied: &GrammarState) -> usize {
        let key = self.lasting_key(applied);
        let mut walks = self.walks.borrow_mut();
        if let Some(index) = walks.iter().position(|(k, _)| *k == key) {
            return index;
        }
        walks.push((key, Walk::new(applied)));
        walks.len() - 1
    }

    /// The [`key`](Self::key) by which a walk is taken over for good: names and
    /// rules are given up only where nothing later asks for them.
    fn lasting_key(&self, applied: &GrammarState) -> GrammarState {
        let alike = if !may_ask(&self.site.source[self.site.end..]) {
            Alike::Cells
        } else if self.first_end() == usize::MAX {
            Alike::Names
        } else {
            Alike::Delimiters
        };
        self.key(applied, alike)
    }

    /// Takes the walk at `index` as far as another has come from a state that
    /// reads as its own does: from there on the two read alike. Where their
    /// states differ in the names of environments, that holds up to the next
    /// `\end`, and where they differ in their rules, up to the next token that
    /// asks for them: the walk keeps its own environments.
    fn join(&self, walks: &mut [(GrammarState, Walk)], index: usize) {
        let walk = &walks[index].1;
        let count = walk.count;
        if walk.refused || walk.converged || count == 0 || !is_shared(count) || walks.len() < 2 {
            return;
        }
        // Only a walk that is further on can be taken over. None has come
        // further than the furthest, so no more of what follows is looked at.
        let furthest = walks.iter().map(|(_, walk)| walk.count).max();
        let Some(furthest) = furthest.filter(|&furthest| furthest > count) else {
            return;
        };
        let asking = self.asks_from(furthest);
        let end = self.first_end();
        // What may be given up, and the last count up to which that holds.
        let (alike, until) = if count < asking {
            (Alike::Cells, asking)
        } else if count < end {
            (Alike::Names, end)
        } else {
            (Alike::Delimiters, usize::MAX)
        };
        // An environment that takes an argument is open only now.
        let own = self.key(&walk.state, alike);
        let ahead = walks.iter().position(|(_, other)| {
            other.count > count
                && other
                    .trail
                    .binary_search_by_key(&count, |(n, _)| *n)
                    .is_ok_and(|i| {
                        let state = &other.trail[i].1;
                        state.may_read_alike(&own) && self.key(state, alike) == own
                    })
        });
        let Some(ahead) = ahead else {
            return;
        };
        let other = &walks[ahead].1;
        let renamed = |state: &GrammarState| {
            if alike == Alike::Delimiters {
                state.clone()
            } else {
                state.named_as(&walks[index].1.state)
            }
        };
        // Past `until` the environments tell, unless they are the same.
        let whole = until == usize::MAX || other.count <= until;
        // The other walk stays for later ones to meet, so only where it has
        // come to is taken, not its trail.
        let (state, reached, refused, converged) = if whole {
            let state = renamed(&other.state);
            // The baseline has the names of the other one.
            let converged = other.converged && state == other.state;
            // Whether the token at `until` is refused is for each environment to
            // say.
            let refused = other.refused && other.count != until;
            (state, other.count, refused, converged)
        } else {
            let held = other.trail.partition_point(|(n, _)| *n <= until);
            let last = held.checked_sub(1).map(|i| &other.trail[i]);
            let Some((reached, state)) = last.filter(|(n, _)| *n > count) else {
                return;
            };
            (renamed(state), *reached, false, false)
        };
        let walk = &mut walks[index].1;
        walk.state = state;
        walk.count = reached;
        walk.refused = refused;
        walk.converged = converged;
    }

    /// What tells the walks apart: states that differ only in a `\left`'s
    /// delimiter share one, as do those whose environments differ only in what
    /// `alike` gives up.
    fn key(&self, applied: &GrammarState, alike: Alike) -> GrammarState {
        // `\end` reads the name with it. `plain` rules out a definition, whose
        // name may not be a character of it.
        let made = self
            .is_plain_from(applied)
            .then(|| applied.reading_alike(alike));
        made.flatten().unwrap_or_else(|| applied.clone())
    }

    /// The index of the first `\end` of what follows, or `usize::MAX`.
    fn first_end(&self) -> usize {
        *self.first_end.get_or_init(|| {
            if !self.site.source[self.site.end..].contains("\\end") {
                return usize::MAX;
            }
            (0..)
                .map_while(|index| self.rest.get(index))
                .position(|terminal| {
                    matches!(terminal, Terminal::Command(id) if id.command().name == "\\end")
                })
                .unwrap_or(usize::MAX)
        })
    }

    /// The index of the first token of what follows that asks which
    /// environment is open, or `limit` if none before that does.
    fn asks_from(&self, limit: usize) -> usize {
        let (mut count, mut found) = self.asked.get();
        while !found && count < limit {
            let Some(terminal) = self.rest.get(count) else {
                break;
            };
            found = reads_the_environment(terminal);
            count += usize::from(!found);
        }
        self.asked.set((count, found));
        count.min(limit)
    }

    /// Whether what follows is read from `applied` without a macro.
    fn is_plain_from(&self, applied: &GrammarState) -> bool {
        self.plain && applied.calls_nothing_since(&self.site.state)
    }

    /// Whether the candidate keeps what the word under the cursor stands in.
    fn fits(&self, applied: &GrammarState, new_text: &str) -> bool {
        let site = &self.site;
        if *self.split.get_or_init(|| site.splits_a_brace()) {
            return false;
        }
        if let Some(word) = *self.closing.get_or_init(|| site.closing_word()) {
            if !begins_with_word(
                &[&site.source[site.at..site.start], new_text].concat(),
                word,
            ) {
                return false;
            }
        }
        let limits = self.limits.get_or_init(|| {
            let end = site.limits_end()?;
            let text = &site.source[..end];
            let tokens = std::iter::successors(next_token(text, site.end, false), |token| {
                next_token(text, token.span.end as usize, false)
            });
            Some((end, tokens.count()))
        });
        if let Some(limits) = *limits {
            if !self.reads_limits(applied, limits) {
                return false;
            }
        }
        self.keeps_closer(applied, new_text)
    }

    /// [`reads_to`] the end of a `\limits`, which is `count` tokens on and at
    /// the byte `end`. A lone `\` in a text asks it of hundreds of candidates,
    /// so it uses the shared tokens and copies no state for the last of them.
    fn reads_limits(&self, applied: &GrammarState, (end, count): (usize, usize)) -> bool {
        if self.percent {
            return reads_to(applied, &self.site.source[..end], self.site.end);
        }
        let mut read: Option<GrammarState> = None;
        for index in 0..count {
            let Some(terminal) = self.rest.get(index) else {
                break;
            };
            let state = read.as_ref().unwrap_or(applied);
            if terminal == Terminal::Space && state.absorbs_space() {
                continue;
            }
            if index + 1 == count {
                return state.permits(terminal);
            }
            match &mut read {
                Some(state) => {
                    if state.feed(terminal).is_err() {
                        return false;
                    }
                }
                None => match applied.fed(terminal) {
                    Some(state) => read = Some(state),
                    None => return false,
                },
            }
        }
        true
    }

    /// Whether the closer of a construct that the replaced word opens stays
    /// its closer: the candidate, whose new text left `applied`, reads up to
    /// its end and is then where the source as it stands is. Where the source
    /// is not read that far, the candidate must write the same opener. True if
    /// the word opens none that is closed.
    fn keeps_closer(&self, applied: &GrammarState, new_text: &str) -> bool {
        let site = &self.site;
        let closer = self.closer.get_or_init(|| {
            let closer = site.closer_of_the_word()?;
            if let Some(line) = &closer.line {
                self.keep_walk(line, closer.end);
            }
            Some(closer)
        });
        let Some(closer) = closer else {
            return true;
        };
        let written = || [&site.source[site.at..site.start], new_text].concat();
        // A candidate that cannot keep it is refused at once, not only when
        // the closer is reached.
        let cannot = match closer.opener {
            // The name must be written again.
            Opener::Environment(name) if closer.name_only => !written()
                .strip_prefix(name)
                .is_some_and(|after| after.starts_with('}')),
            opener if closer.line.is_none() => !writes_opener(&written(), opener),
            // Nothing is opened or waited for, so nothing takes the closer.
            _ => {
                !closer.name_only
                    && applied.position() == Position::List
                    && applied.open_constructs().count() <= closer.open
            }
        };
        if cannot {
            return false;
        }
        let Some(line) = &closer.line else {
            return true;
        };
        let text = &site.source[..closer.end];
        let mut state = applied.clone();
        let mut at = site.end;
        loop {
            // From here on it reads as the source does.
            if line.is_at(at, &state) {
                return true;
            }
            let Some(token) = next_token(text, at, state.lex_mode()) else {
                return state == line.expected;
            };
            if state.feed(token.terminal()).is_err() {
                return false;
            }
            at = token.span.end as usize;
        }
    }

    /// Keeps the reading of `line`, which ends at `end`, as a walk, so that
    /// a candidate that writes the same opener does not read it again. In
    /// math, the shared tokens differ from those of the line by spaces at
    /// most.
    fn keep_walk(&self, line: &Line, end: usize) {
        // A `%` may be lexed otherwise on the way.
        let percent = self.percent && has_percent(&self.site.source[self.site.end..end]);
        // Without a state at the very end of the range, a token runs across
        // it, and what the walk would count is not what follows.
        let Some(from) = &line.from else {
            return;
        };
        if percent || from.lex_mode() || line.expected.lex_mode() {
            return;
        }
        let text = &self.site.source[..end];
        let mut walk = Walk::new(&line.expected);
        let mut at = self.site.end;
        while let Some(token) = next_token(text, at, false) {
            at = token.span.end as usize;
            walk.count += 1;
        }
        let key = self.lasting_key(from);
        let mut walks = self.walks.borrow_mut();
        if walks.iter().all(|(k, _)| *k != key) {
            walks.push((key, walk));
        }
    }

    /// The closers of what follows that have no opener there.
    fn unmatched(&self) -> &[Unmatched<'a>] {
        self.unmatched
            .get_or_init(|| unmatched_closers(self.site.source, self.site.end))
    }

    /// The first `\right` or `\end` of what follows that neither a construct
    /// there nor one that is open at the range waits for.
    fn unclaimed(&self, kind: Kind) -> Option<Unmatched<'a>> {
        let mut open: Vec<Option<String>> = self
            .site
            .state
            .open_constructs()
            .filter(|c| match kind {
                Kind::Right => c.command.as_deref() == Some("\\left"),
                _ => c.row.is_some(),
            })
            .map(|c| c.command)
            .collect();
        self.unmatched()
            .iter()
            .filter(|u| u.kind == kind)
            .find(|u| {
                let claim = open
                    .iter()
                    .position(|command| kind == Kind::Right || command.as_deref() == u.name);
                claim.map(|i| open.remove(i)).is_none()
            })
            .copied()
    }

    /// Where the first closer of what follows is, if the construct that
    /// `small` has innermost open is one of `kind` and the closer is not: it
    /// cannot be read. `None` also where a macro might close the construct
    /// first.
    fn barrier(&self, kind: Kind, small: &GrammarState) -> Option<usize> {
        let first = self.unmatched().first()?;
        let ruled = first.kind != kind && self.is_plain_from(small);
        (ruled && self.is_inside(kind, small, first.index)).then_some(first.index)
    }

    /// Whether `state`, or the state a few tokens on and before the token
    /// `end`, has a construct of `kind` innermost. An environment that may
    /// take an argument, as `matrix*` does, opens at the first token after its
    /// name.
    fn is_inside(&self, kind: Kind, state: &GrammarState, end: usize) -> bool {
        let inside = |state: &GrammarState| {
            state.open_constructs().next().is_some_and(|c| match kind {
                Kind::Right => c.command.as_deref() == Some("\\left"),
                _ => c.row.is_some(),
            })
        };
        if inside(state) {
            return true;
        }
        let mut state = state.clone();
        (0..end.min(2)).any(|index| {
            let read = self.rest.get(index);
            read.is_some_and(|t| state.feed(t).is_ok() && inside(&state))
        })
    }
}

/// The kind of closer that the larger shape writes and the smaller does not,
/// with the environment's name for an `\end`.
fn written_closer<'t>(larger: &'t str, smaller: &str) -> Option<(Kind, Option<&'t str>)> {
    let find = |text: &str, word: &str| {
        let mut at = 0;
        while let Some(token) = next_token(text, at, false) {
            at = token.span.end as usize;
            if token.text == word {
                return Some(at);
            }
        }
        None
    };
    if let Some(at) = find(larger, "\\end").filter(|_| find(smaller, "\\end").is_none()) {
        return Some((Kind::End, braced_name(&larger[at..])));
    }
    let right = find(larger, "\\right").is_some() && find(smaller, "\\right").is_none();
    right.then_some((Kind::Right, None))
}

/// The closers of `source[from..]` whose openers are not in it, in order.
fn unmatched_closers(source: &str, from: usize) -> Vec<Unmatched<'_>> {
    let text = &source[from..];
    let mut tokens = std::iter::successors(next_token(text, 0, false), |token| {
        next_token(text, token.span.end as usize, false)
    })
    .enumerate();
    let mut open = [0_usize; 4];
    let mut found = Vec::new();
    while let Some((index, token)) = tokens.next() {
        let (kind, opens) = match token.text {
            "{" | "\\bgroup" => (Kind::Brace, true),
            "}" | "\\egroup" => (Kind::Brace, false),
            "\\left" => (Kind::Right, true),
            "\\right" => (Kind::Right, false),
            "\\begin" => (Kind::End, true),
            "\\end" => (Kind::End, false),
            "\\begingroup" => (Kind::Group, true),
            "\\endgroup" => (Kind::Group, false),
            _ => continue,
        };
        let depth = &mut open[kind as usize];
        if opens {
            *depth += 1;
            continue;
        }
        if *depth > 0 {
            *depth -= 1;
            continue;
        }
        let name = (kind == Kind::End)
            .then(|| braced_name(&text[token.span.end as usize..]))
            .flatten();
        // Past its delimiter or name; without one it cannot be read through.
        let through = match kind {
            Kind::Right => tokens
                .find(|(_, t)| !matches!(t.kind, TokenKind::Space | TokenKind::Comment { .. }))
                .map_or(usize::MAX, |(i, _)| i + 1),
            Kind::End => tokens
                .find(|(_, t)| t.kind == TokenKind::EndGroup)
                .map_or(usize::MAX, |(i, _)| i + 1),
            Kind::Brace | Kind::Group => index + 1,
        };
        found.push(Unmatched {
            kind,
            index,
            through,
            name,
        });
    }
    found
}

/// Whether `text` starts with the control word `word`.
fn begins_with_word(text: &str, word: &str) -> bool {
    next_token(text, 0, false).is_some_and(|t| t.text == word)
}

/// Whether `text` writes `opener` again, and no closer for it.
fn writes_opener(text: &str, opener: Opener<'_>) -> bool {
    let (open, close) = opener.words();
    let mut at = 0;
    while let Some(token) = next_token(text, at, false) {
        at = token.span.end as usize;
        if token.text == close {
            return false;
        }
    }
    begins_with_word(text, open)
        && match opener {
            Opener::Environment(name) => braced_name(&text[open.len()..]) == Some(name),
            Opener::Left | Opener::Group => true,
        }
}

/// Whether `text` may have a token that [`reads_the_environment`].
fn may_ask(text: &str) -> bool {
    [
        "&",
        "\\\\",
        "\\end",
        "\\newline",
        "\\cr",
        "\\hline",
        "\\hdashline",
        "\\tag",
    ]
    .iter()
    .any(|word| text.contains(word))
}

/// Whether `state` accepts every token of `text` from `at`.
fn reads_to(state: &GrammarState, text: &str, mut at: usize) -> bool {
    let Some(token) = next_token(text, at, state.lex_mode()) else {
        return true;
    };
    // Most refusals are of the first token, which needs no copy.
    let Some(mut state) = state.fed(token.terminal()) else {
        return false;
    };
    at = token.span.end as usize;
    while let Some(token) = next_token(text, at, state.lex_mode()) {
        if state.feed(token.terminal()).is_err() {
            return false;
        }
        at = token.span.end as usize;
    }
    true
}

/// The kinds of construct that a closer ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Brace,
    Right,
    End,
    Group,
}

/// A closer of what follows whose opener is not there. Positions count tokens.
#[derive(Clone, Copy, Debug)]
struct Unmatched<'a> {
    kind: Kind,
    /// Where it is.
    index: usize,
    /// Past its delimiter or name, or `usize::MAX` without one.
    through: usize,
    /// The name of an `\end`.
    name: Option<&'a str>,
}

/// The tokens of what follows the range, lexed as they are first asked for.
/// Only for a text without `%`, which every state lexes alike.
#[derive(Debug)]
struct Rest<'a> {
    source: &'a str,
    /// The tokens so far, and the byte that the next one is lexed from.
    lexed: RefCell<(Vec<Terminal<'a>>, usize)>,
}

impl<'a> Rest<'a> {
    fn new(source: &'a str, from: usize) -> Self {
        Self {
            source,
            lexed: RefCell::new((Vec::new(), from)),
        }
    }

    fn get(&self, index: usize) -> Option<Terminal<'a>> {
        let (tokens, at) = &mut *self.lexed.borrow_mut();
        while tokens.len() <= index {
            let token = next_token(self.source, *at, false)?;
            *at = token.span.end as usize;
            tokens.push(token.terminal());
        }
        tokens.get(index).copied()
    }
}

/// The state that candidates are compared with, read along what follows as far
/// as asked.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
struct Baseline {
    state: GrammarState,
    /// The tokens read.
    count: usize,
    /// Whether the next token was refused.
    refused: bool,
    /// Whether nothing more is read: a refusal, or the end of the source.
    stopped: bool,
    /// Whether it came to lex a `%` otherwise than the shared tokens have it.
    diverged: bool,
    /// Whether it is the source as it stands, and not without the range.
    original: bool,
    /// The expansions counted once all is read, where that is known.
    total: Option<u16>,
    /// The state after each [`is_checkpoint`] number of tokens, in order.
    checkpoints: Vec<(usize, GrammarState)>,
    /// A reading of the same tokens that has been made already, from a state
    /// that this one may come to.
    ahead: Option<Box<Baseline>>,
}

impl Baseline {
    /// For `state` after `count` tokens of what follows the range.
    fn new(state: GrammarState, count: usize) -> Self {
        Self {
            checkpoints: vec![(count, state.clone())],
            state,
            count,
            refused: false,
            stopped: false,
            diverged: false,
            original: false,
            total: None,
            ahead: None,
        }
    }

    /// Reads on until `target` tokens are read, if that many are accepted, and
    /// gives how many of them are.
    fn read_to(&mut self, rest: &Rest<'_>, target: usize, percent: bool) -> usize {
        while self.count < target && !self.stopped {
            if is_checkpoint(self.count) && self.adopt() {
                continue;
            }
            if percent && self.state.lex_mode() {
                self.diverged = true;
                self.stopped = true;
                break;
            }
            let Some(terminal) = rest.get(self.count) else {
                self.stopped = true;
                self.total = Some(self.state.expansions());
                break;
            };
            if self.state.feed(terminal).is_err() {
                self.stopped = true;
                self.refused = true;
                self.total = Some(self.state.expansions());
                break;
            }
            self.count += 1;
            if is_checkpoint(self.count) {
                self.checkpoints.push((self.count, self.state.clone()));
            }
        }
        self.count.min(target)
    }

    /// Takes over the reading that was made already, if this one has come to
    /// its state: from there on they are the same.
    fn adopt(&mut self) -> bool {
        let met = self.ahead.as_ref().is_some_and(|ahead| {
            ahead
                .checkpoints
                .binary_search_by_key(&self.count, |(n, _)| *n)
                .is_ok_and(|i| ahead.checkpoints[i].1 == self.state)
        });
        let Some(ahead) = self.ahead.take_if(|_| met) else {
            return false;
        };
        let further = ahead.checkpoints.partition_point(|(n, _)| *n <= self.count);
        self.checkpoints
            .extend_from_slice(&ahead.checkpoints[further..]);
        self.state = ahead.state;
        self.count = ahead.count;
        self.refused = ahead.refused;
        self.stopped = ahead.stopped;
        self.diverged = ahead.diverged;
        self.total = ahead.total;
        true
    }

    /// Whether `state` is the kept one after `count` tokens.
    fn is_at(&self, count: usize, state: &GrammarState) -> bool {
        self.checkpoints
            .binary_search_by_key(&count, |(n, _)| *n)
            .is_ok_and(|i| {
                let kept = &self.checkpoints[i].1;
                // A state that has called a macro counts more, and would
                // never be the kept one. Once all is read, what the rest
                // costs is known.
                *kept == *state
                    || self.total.is_some_and(|total| {
                        let more = total.saturating_sub(kept.expansions());
                        state.alike_within_budget(kept, more)
                    })
            })
    }
}

/// Whether the baseline's state after `count` tokens is kept to compare with.
/// States converge at once or late, so the kept ones thin out.
fn is_checkpoint(count: usize) -> bool {
    count <= 8 || count.is_power_of_two() || count % 64 == 0
}

/// A candidate's state on its way through what follows, as far as any
/// question has taken it.
#[derive(Debug)]
struct Walk {
    state: GrammarState,
    count: usize,
    refused: bool,
    /// Whether the state is the baseline's after `count` tokens.
    converged: bool,
    /// The state after each [`is_shared`] number of tokens read, in order,
    /// for other walks to meet.
    trail: Vec<(usize, GrammarState)>,
}

impl Walk {
    fn new(applied: &GrammarState) -> Self {
        Self {
            state: applied.clone(),
            count: 0,
            refused: false,
            converged: false,
            trail: Vec::new(),
        }
    }

    /// Reads the next token. `false` if there is none or it is refused, `None`
    /// if the shared token may not be the one that the state lexes.
    fn step(&mut self, rest: &Rest<'_>, percent: bool) -> Option<bool> {
        if self.refused {
            return Some(false);
        }
        if percent && self.state.lex_mode() {
            return None;
        }
        let Some(terminal) = rest.get(self.count) else {
            return Some(false);
        };
        if self.state.feed(terminal).is_err() {
            self.refused = true;
            return Some(false);
        }
        self.count += 1;
        if is_shared(self.count) {
            self.trail.push((self.count, self.state.clone()));
        }
        Some(true)
    }
}

/// Whether walks keep their state after `count` tokens to compare.
fn is_shared(count: usize) -> bool {
    count.is_power_of_two() || count % 64 == 0
}

/// Whether `text` has a `%` that is not `\%`, which some arguments take for a
/// character and elsewhere starts a comment.
fn has_percent(text: &str) -> bool {
    text.match_indices('%').any(|(i, _)| {
        let before = &text[..i];
        (before.len() - before.trim_end_matches('\\').len()) % 2 == 0
    })
}

/// How many tokens of what follows to read for `new_text`.
///
/// A closer that the text already has, or one that an opener takes from an
/// enclosing construct, is refused only where it stands, however far that is.
/// So a new text that opens or closes something is read against all of it.
fn window(new_text: &str) -> usize {
    let mut groups = 0_usize;
    let mut at = 0;
    while let Some(token) = next_token(new_text, at, false) {
        at = token.span.end as usize;
        match token.text {
            "{" => groups += 1,
            "}" if groups > 0 => groups -= 1,
            "}" | "[" | "]" | "$" | "\\(" | "\\)" | "\\[" | "\\]" | "\\left" | "\\right"
            | "\\begin" | "\\end" | "\\begingroup" | "\\endgroup" | "\\bgroup" | "\\egroup" => {
                return usize::MAX;
            }
            _ => {}
        }
    }
    if groups == 0 { WINDOW } else { usize::MAX }
}

/// Whether [`MODEL_DENY`] names the command that `terminal` is.
fn denied(terminal: Terminal<'_>) -> bool {
    let name = match terminal {
        Terminal::Command(id) => id.command().name,
        Terminal::Name(name) => name,
        Terminal::ControlSpace => "\\ ",
        Terminal::Verb { .. } | Terminal::OpenVerb { .. } => "\\verb",
        _ => return false,
    };
    MODEL_DENY.contains(name)
}

/// A range to replace, and what has been read before it.
#[derive(Debug)]
struct Site<'a> {
    /// Has read `source[..at]`.
    state: Cow<'a, GrammarState>,
    source: &'a str,
    at: usize,
    start: usize,
    end: usize,
    /// Where [`read`](Self::read) puts together what it lexes.
    joined: RefCell<String>,
}

impl<'a> Site<'a> {
    fn new(state: &'a GrammarState, source: &'a str, at: u32, replace: Span) -> Option<Self> {
        let (at, start, end) = (at as usize, replace.start as usize, replace.end as usize);
        source.get(at..start)?;
        source.get(start..end)?;
        source.get(end..)?;
        Some(Self {
            state: Cow::Borrowed(state),
            source,
            at,
            start,
            end,
            joined: RefCell::default(),
        })
    }

    /// Where a word of the source, or a character and its combining marks, runs
    /// across `at`, what has been read before it is not how the source reads:
    /// `at` moves back to the start of the token, whose first part is then
    /// lexed with a new text. Gives whether nothing before the token is
    /// refused, if it moved.
    fn rewind_to_token(&mut self) -> Option<bool> {
        let before = &self.source[..self.at];
        let escapes = (before.len() - before.trim_end_matches('\\').len()) % 2 == 1;
        let inside = ends_in_control_word(before) && self.source[self.at..].starts_with(is_word);
        let start = if escapes {
            self.at - 1
        } else if inside {
            before.trim_end_matches(is_word).len() - 1
        } else if self.source[self.at..].starts_with(is_mark) {
            marked_start(before)?
        } else {
            return None;
        };
        let (state, clean) = self.state.reread(&self.source[..start]);
        self.state = Cow::Owned(state);
        self.at = start;
        Some(clean)
    }

    /// Step 1. `None` if a token is refused, by the grammar or by `allow`, or
    /// if the source around the new text would not be lexed as it was read: a
    /// control word that runs into a letter, or a comment that takes what
    /// follows.
    ///
    /// The source between `at` and the range is lexed together with the new
    /// text, so that a word that one begins and the other ends is one word.
    fn read(&self, new_text: &str, allow: impl Fn(Terminal<'_>) -> bool) -> Option<GrammarState> {
        let kept = &self.source[self.at..self.start];
        let rest = &self.source[self.end..];
        // What follows, as far as its first character that is not a space.
        let peek = rest
            .char_indices()
            .find(|&(_, c)| !is_space(c))
            .map_or(rest.len(), |(i, c)| i + c.len_utf8());
        let mut joined = self.joined.borrow_mut();
        joined.clear();
        joined.extend([kept, new_text, &rest[..peek]]);
        let length = kept.len() + new_text.len();
        if ends_in_control_word(&self.source[..self.at])
            && joined.starts_with(|c: char| c.is_ascii_alphabetic() || c == '@')
        {
            return None;
        }
        // Copied once the first token is accepted: most candidates that are
        // refused are refused there.
        let mut read: Option<GrammarState> = None;
        let mut at = 0;
        while at < length {
            let lex_mode = read.as_ref().unwrap_or(&self.state).lex_mode();
            let token = next_token(&joined, at, lex_mode)?;
            let text_end = at + token.text.len();
            if text_end > length && !joined[length..text_end].chars().all(is_space) {
                return None;
            }
            let terminal = token.terminal();
            // What the user typed is not the candidate's to answer for.
            if text_end > kept.len() && !allow(terminal) {
                return None;
            }
            match &mut read {
                Some(state) => state.feed(terminal).ok()?,
                None => read = Some(self.state.fed(terminal)?),
            }
            at = token.span.end as usize;
        }
        Some(read.unwrap_or_else(|| GrammarState::clone(&self.state)))
    }

    /// The source as it stands, read to the end of the range: the state, and
    /// the byte it has come to, which is past the range where a token of the
    /// source runs across its end. `None` if something from `at` is refused.
    /// What `state` has read is taken to be without error.
    fn original(&self) -> Option<(GrammarState, usize)> {
        let mut state = GrammarState::clone(&self.state);
        let mut at = self.at;
        while at < self.end {
            let Some(token) = next_token(self.source, at, state.lex_mode()) else {
                break;
            };
            state.feed(token.terminal()).ok()?;
            at = token.span.end as usize;
        }
        Some((state, at))
    }

    /// How many tokens of space stand from the end of the range to `at`, if
    /// nothing else does. A control word takes the space after it, so the
    /// source as it stands has often read past the range.
    fn spaces_to(&self, at: usize) -> Option<usize> {
        let mut position = self.end;
        let mut count = 0;
        while position < at {
            let token = next_token(self.source, position, false)?;
            if token.kind != TokenKind::Space {
                return None;
            }
            position = token.span.end as usize;
            count += 1;
        }
        (position == at).then_some(count)
    }

    /// The state with the range deleted.
    fn without(&self) -> GrammarState {
        let kept = &self.source[self.at..self.start];
        let mut state = GrammarState::clone(&self.state);
        let mut at = 0;
        while let Some(token) = next_token(kept, at, state.lex_mode()) {
            // A word that is still being typed may be refused; it is left out.
            let _ = state.feed(token.terminal());
            at = token.span.end as usize;
        }
        state
    }

    /// [`Validator::reach`], lexing each token as the state asks.
    fn reach_in_step(&self, applied: &GrammarState, target: usize) -> (usize, bool) {
        let rest = &self.source[self.end..];
        let mut state = applied.clone();
        let mut at = 0;
        let mut count = 0;
        while count < target {
            let Some(token) = next_token(rest, at, state.lex_mode()) else {
                break;
            };
            at = token.span.end as usize;
            if state.feed(token.terminal()).is_err() {
                return (count, true);
            }
            count += 1;
        }
        (count, false)
    }

    /// Step 2 as it is written, both states reading each token as the
    /// candidate lexes it.
    fn keeps_in_step(&self, applied: &GrammarState, window: usize) -> bool {
        let rest = &self.source[self.end..];
        let mut state = applied.clone();
        let mut baseline = self.without();
        let mut at = 0;
        for _ in 0..window {
            if state == baseline {
                break;
            }
            let Some(token) = next_token(rest, at, state.lex_mode()) else {
                break;
            };
            at = token.span.end as usize;
            let terminal = token.terminal();
            let accepted = state.feed(terminal).is_ok();
            if baseline.feed(terminal).is_err() {
                break;
            }
            if !accepted {
                return false;
            }
        }
        true
    }

    /// Where the closer ends that matches the command word at `at`, and how
    /// the source as it stands is read up to there, if that word opens a
    /// construct. Also for the name of a `\begin{` at `at`.
    fn closer_of_the_word(&self) -> Option<Closer<'a>> {
        if self.end <= self.at {
            return None;
        }
        let (opener, after) = self.opener_at()?;
        let end = closer_end(self.source, after, opener)?;
        // A closer that is replaced too is not one to keep.
        if end <= self.end {
            return None;
        }
        let name_only =
            matches!(opener, Opener::Environment(_)) && !self.source[self.at..].starts_with('\\');
        Some(Closer {
            end,
            line: self.line(opener, after, end),
            opener,
            name_only,
            open: self.state.open_constructs().count(),
        })
    }

    /// The source as it stands, read up to `end`, or `None` if it is refused
    /// on the way.
    fn line(&self, opener: Opener<'_>, after: usize, end: usize) -> Option<Line> {
        // A `\left` whose delimiter is still to be typed is given one.
        let delimited = next_significant(self.source, after)
            .is_some_and(|t| katex_catalog::is_delimiter(t.text));
        let mut missing = matches!(opener, Opener::Left) && !delimited;
        let mut state = GrammarState::clone(&self.state);
        let mut at = self.at;
        let mut checkpoints = Vec::new();
        let mut count = 0;
        let mut from = None;
        let text = &self.source[..end];
        while let Some(token) = next_token(text, at, state.lex_mode()) {
            state.feed(token.terminal()).ok()?;
            at = token.span.end as usize;
            if std::mem::take(&mut missing) {
                state.feed(next_token("(", 0, false)?.terminal()).ok()?;
            }
            // From the range on, which is where the candidates read.
            if at == self.end {
                from = Some(state.clone());
            }
            if at >= self.end {
                if is_checkpoint(count) {
                    checkpoints.push((at, state.clone()));
                }
                count += 1;
            }
        }
        Some(Line {
            from,
            expected: state,
            checkpoints,
        })
    }

    /// The `\right`, `\end` or `\endgroup` that the whole word under the
    /// cursor is, if it closes a construct that is open there.
    fn closing_word(&self) -> Option<&'a str> {
        if self.end <= self.at {
            return None;
        }
        let word = &self.source[self.at..self.end];
        let before = &self.source[..self.at];
        if (before.len() - before.trim_end_matches('\\').len()) % 2 == 1 {
            return None;
        }
        let open = |command: &str| {
            self.state
                .open_constructs()
                .any(|c| c.command.as_deref() == Some(command))
        };
        let after = &self.source[self.end..];
        let closes = match word {
            "\\right" => {
                open("\\left")
                    && next_significant(after, 0)
                        .is_some_and(|t| katex_catalog::is_delimiter(t.text))
            }
            "\\end" => braced_name(after).is_some_and(|name| {
                self.state
                    .open_constructs()
                    .any(|c| c.row.is_some() && c.command.as_deref() == Some(name))
            }),
            "\\endgroup" => open("\\begingroup"),
            _ => false,
        };
        closes.then_some(word)
    }

    /// Where the `\limits` or `\nolimits` ends that the replaced range, or a
    /// braced argument after it, is the operator of.
    fn limits_end(&self) -> Option<usize> {
        let mut at = self.end;
        let mut grouped = false;
        loop {
            let token = next_significant(self.source, at)?;
            at = token.span.end as usize;
            match token.text {
                "{" => {
                    at = group_end(self.source, at)?;
                    grouped = true;
                }
                "\\limits" | "\\nolimits" => break,
                _ => return None,
            }
        }
        // A word that is being typed is the operator. Anything else is asked
        // for no more than the source as it stands gives.
        let typed = !grouped && self.end > self.start;
        (typed || reads_to(&self.state, &self.source[..at], self.at)).then_some(at)
    }

    /// Whether the range is a lone `\` that makes a `\{` or `\}` with what
    /// follows, and that brace has no partner as a brace of its own.
    fn splits_a_brace(&self) -> bool {
        if &self.source[self.start..self.end] != "\\" {
            return false;
        }
        let after = &self.source[self.end..];
        if after.starts_with('}') {
            let mut depth = 0_usize;
            let mut at = 0;
            let before = &self.source[..self.start];
            while let Some(token) = next_token(before, at, false) {
                at = token.span.end as usize;
                match token.kind {
                    TokenKind::BeginGroup => depth += 1,
                    TokenKind::EndGroup => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
            return depth == 0;
        }
        after.starts_with('{') && group_end(after, 1).is_none()
    }

    /// The construct that the word at `at` opens, and where to look for its
    /// closer from.
    fn opener_at(&self) -> Option<(Opener<'a>, usize)> {
        let source = self.source;
        let (before, tail) = source.split_at(self.at);
        if let Some(name) = tail.strip_prefix('\\') {
            let odd = (before.len() - before.trim_end_matches('\\').len()) % 2 == 1;
            let length = name.len() - name.trim_start_matches(is_word).len();
            let after = self.at + 1 + length;
            let opener = match &name[..length] {
                _ if odd => return None,
                "left" => Opener::Left,
                "begingroup" => Opener::Group,
                "begin" => Opener::Environment(braced_name(&source[after..])?),
                _ => return None,
            };
            return Some((opener, after));
        }
        // The name in `\begin{`.
        let begin = before.trim_end().strip_suffix('{')?.trim_end();
        let length = tail.len() - tail.trim_start_matches(is_environment).len();
        (begin.ends_with("\\begin") && tail[length..].starts_with('}') && length > 0)
            .then(|| (Opener::Environment(&tail[..length]), self.at + length + 1))
    }
}

/// The later closer of what the replaced word opens.
#[derive(Debug)]
struct Closer<'a> {
    /// Where it ends.
    end: usize,
    /// The source up to there, if it can be read.
    line: Option<Line>,
    opener: Opener<'a>,
    /// Whether an environment's name is replaced and not a command.
    name_only: bool,
    /// The constructs open before the range.
    open: usize,
}

/// The source as it stands, read from the range to a closer.
#[derive(Debug)]
struct Line {
    /// The state at the end of the range, unless a token runs across it.
    from: Option<GrammarState>,
    /// The state at the end of the closer.
    expected: GrammarState,
    /// The state at the byte after each [`is_checkpoint`] number of tokens
    /// past the range.
    checkpoints: Vec<(usize, GrammarState)>,
}

impl Line {
    fn is_at(&self, at: usize, state: &GrammarState) -> bool {
        self.checkpoints
            .binary_search_by_key(&at, |(n, _)| *n)
            .is_ok_and(|i| self.checkpoints[i].1 == *state)
    }
}

/// A word that opens what a later word closes.
#[derive(Clone, Copy, Debug)]
enum Opener<'a> {
    Left,
    Group,
    /// `\begin` of this environment.
    Environment(&'a str),
}

impl Opener<'_> {
    /// The words that open and close it.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Left => ("\\left", "\\right"),
            Self::Group => ("\\begingroup", "\\endgroup"),
            Self::Environment(_) => ("\\begin", "\\end"),
        }
    }
}

/// The end of the closer of `opener` in `source`, looked for from `from`.
/// `None` also where something that the construct cannot reach past comes
/// first: the end of a group or environment around it, or, for a `\left` or
/// `\begingroup`, a cell separator.
fn closer_end(source: &str, from: usize, opener: Opener<'_>) -> Option<usize> {
    let (open, close) = opener.words();
    let spans_cells = matches!(opener, Opener::Environment(_));
    let mut depth = 0_usize;
    let (mut braces, mut environments) = (0_usize, 0_usize);
    let mut at = from;
    while let Some(token) = next_token(source, at, false) {
        at = token.span.end as usize;
        match token.text {
            "{" => braces += 1,
            "}" => braces = braces.checked_sub(1)?,
            "\\begin" if !spans_cells => environments += 1,
            "\\end" if !spans_cells => environments = environments.checked_sub(1)?,
            "&" if !spans_cells && braces == 0 && environments == 0 => return None,
            _ => {}
        }
        if token.text == open {
            depth += 1;
        } else if token.text == close && depth > 0 {
            depth -= 1;
        } else if token.text == close && braces == 0 && environments == 0 {
            return match opener {
                Opener::Group => Some(at),
                Opener::Left => next_significant(source, at).map(|t| t.span.end as usize),
                Opener::Environment(name) => {
                    braced_name(&source[at..]).filter(|found| *found == name)?;
                    let brace = source[at..].find('}')?;
                    Some(at + brace + 1)
                }
            };
        }
    }
    None
}

/// The end of the group whose `{` ends at `at`.
fn group_end(source: &str, mut at: usize) -> Option<usize> {
    let mut depth = 1_usize;
    while let Some(token) = next_token(source, at, false) {
        at = token.span.end as usize;
        match token.kind {
            TokenKind::BeginGroup => depth += 1,
            TokenKind::EndGroup => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(at);
        }
    }
    None
}

/// The first token from `at` that is no space or comment.
fn next_significant(source: &str, mut at: usize) -> Option<Token<'_>> {
    loop {
        let token = next_token(source, at, false)?;
        if !matches!(token.kind, TokenKind::Space | TokenKind::Comment { .. }) {
            return Some(token);
        }
        at = token.span.end as usize;
    }
}

/// The name in the braces that `text` starts with, past any space.
fn braced_name(text: &str) -> Option<&str> {
    let inside = text.trim_start().strip_prefix('{')?;
    let length = inside.len() - inside.trim_start_matches(is_environment).len();
    (length > 0 && inside[length..].starts_with('}')).then(|| &inside[..length])
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '@'
}

fn is_environment(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '*'
}

/// Where the character starts that ends `text`, with any marks it has, if a
/// mark written after `text` would be one of its own. Space and a command take
/// none.
fn marked_start(text: &str) -> Option<usize> {
    let base = text.trim_end_matches(is_mark);
    let last = base.chars().next_back().filter(|&c| !is_space(c))?;
    let start = base.len() - last.len_utf8();
    let before = &base[..start];
    let escaped = (before.len() - before.trim_end_matches('\\').len()) % 2 == 1;
    (!escaped && !ends_in_control_word(base)).then_some(start)
}

/// A mark that `KaTeX`'s lexer takes with the character before it.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}')
}

/// The space that `KaTeX`'s lexer knows.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\r' | '\n' | '\t')
}

/// Whether a letter written after `text` would become part of its last word.
fn ends_in_control_word(text: &str) -> bool {
    let name = |c: char| c.is_ascii_alphabetic() || c == '@';
    let before = text.trim_end_matches(name);
    let backslashes = before.len() - before.trim_end_matches('\\').len();
    before.len() < text.len() && backslashes % 2 == 1
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{Kind, Shape, Validator, unmatched_closers, window, written_closer};
    use crate::grammar::view::Reader;
    use crate::grammar::{Grammar, GrammarState, Macro, Strictness};
    use crate::{
        CandidateSource, CompletionContext, ContextKind, MathMode, Proposal, Span, TabStop,
        TriggerKind, next_token,
    };

    fn accepts(state: &GrammarState, source: &str, replace: Span, new_text: &str) -> bool {
        Validator::new(state, source, replace).is_some_and(|v| v.accepts(new_text))
    }

    fn choose_shape(
        state: &GrammarState,
        source: &str,
        replace: Span,
        larger: &str,
        smaller: &str,
    ) -> Option<Shape> {
        Validator::new(state, source, replace)?.choose_shape(larger, smaller)
    }

    fn accepts_proposal(context: &CompletionContext<'_>, proposal: &Proposal) -> bool {
        Validator::new(context.state, context.source, context.replace)
            .is_some_and(|v| v.accepts_proposal(context, proposal))
    }

    fn grammar() -> Arc<Grammar> {
        Grammar::new(MathMode::Display, Strictness::Default, &[])
            .unwrap_or_else(|e| panic!("{e:?}"))
    }

    fn state_after(source: &str) -> GrammarState {
        state_with(source, &[])
    }

    fn state_with(source: &str, macros: &[Macro]) -> GrammarState {
        read_with(source, macros).0
    }

    /// The state after `source`, whether nothing of it was refused, and
    /// whether it ends inside a comment or a `\verb`.
    fn read_with(source: &str, macros: &[Macro]) -> (GrammarState, bool, bool) {
        let grammar = Grammar::new(MathMode::Display, Strictness::Default, macros)
            .unwrap_or_else(|e| panic!("{e:?}"));
        let mut reader = Reader::new(&grammar);
        let mut at = 0;
        while let Some(token) = next_token(source, at, reader.state().lex_mode()) {
            reader.feed(&token);
            at = token.span.end as usize;
        }
        let commented = reader.in_comment_or_verb();
        (reader.state().clone(), reader.is_clean(), commented)
    }

    fn span(start: usize, end: usize) -> Span {
        let offset = |n| u32::try_from(n).unwrap_or_else(|e| panic!("{e}"));
        Span {
            start: offset(start),
            end: offset(end),
        }
    }

    /// Splits `«…»`, the replaced range, out of a marked source, and reads the
    /// source up to it.
    fn site(marked: &str) -> (GrammarState, String, Span) {
        let (before, tail) = marked.split_once('«').unwrap_or_else(|| panic!("{marked}"));
        let (replaced, after) = tail.split_once('»').unwrap_or_else(|| panic!("{marked}"));
        let source = [before, replaced, after].concat();
        let range = span(before.len(), before.len() + replaced.len());
        (state_after(before), source, range)
    }

    fn ok(marked: &str, new_text: &str) -> bool {
        let (state, source, range) = site(marked);
        accepts(&state, &source, range, new_text)
    }

    #[track_caller]
    fn assert_shape(expected: Option<Shape>, marked: &str, larger: &str, smaller: &str) {
        let (state, source, range) = site(marked);
        assert_eq!(
            choose_shape(&state, &source, range, larger, smaller),
            expected,
            "{marked}"
        );
    }

    // The KaTeX outcomes below are of 0.19.1's `renderToString` with
    // `throwOnError`, in display mode.

    #[test]
    fn a_double_subscript_is_refused() {
        // `\sum_{}^{}_{i}`: "Double subscript". `\sum_{i}`: renders.
        assert!(!ok("«\\su»_{i}", "\\sum_{}^{}"));
        assert!(ok("«\\su»_{i}", "\\sum"));
        assert_shape(Some(Shape::Smaller), "«\\su»_{i}", "\\sum_{}^{}", "\\sum");
        // `\sum_{}^{}^2`: "Double superscript". `\sum^2`: renders.
        assert_shape(Some(Shape::Smaller), "«\\su»^2", "\\sum_{}^{}", "\\sum");
        // `\sum_{}^{} x`: renders.
        assert_shape(Some(Shape::Larger), "«\\su» x", "\\sum_{}^{}", "\\sum");
    }

    /// `reads_limits` spares copies and lexing, and says what `reads_to` says.
    #[test]
    fn a_following_limits_is_read_as_the_source_has_it() {
        let commands = katex_catalog::commands().iter();
        let texts: Vec<&str> = commands
            .filter_map(|c| c.completion.map(|k| k.insert_text))
            .collect();
        for rest in [
            " \\limits",
            "\\limits_i",
            " {x}{y} \\nolimits",
            "{ \\limits",
        ] {
            for before in ["", "\\text{", "\\mathop{x}"] {
                let state = state_after(before);
                let source = format!("{before}\\{rest}");
                let range = span(before.len(), before.len() + 1);
                let check =
                    Validator::new(&state, &source, range).unwrap_or_else(|| panic!("{source}"));
                let Some(end) = check.site.limits_end() else {
                    continue;
                };
                let from = check.site.end;
                let mut at = from;
                let mut count = 0;
                while let Some(token) = next_token(&source[..end], at, false) {
                    at = token.span.end as usize;
                    count += 1;
                }
                for text in &texts {
                    let Some(applied) = check.site.read(text, |_| true) else {
                        continue;
                    };
                    assert_eq!(
                        check.reads_limits(&applied, (end, count)),
                        super::reads_to(&applied, &source[..end], from),
                        "{before} {text} {rest}"
                    );
                }
            }
        }
    }

    #[test]
    fn an_auto_paired_brace_is_not_doubled() {
        // `{a}}`: "Expected 'EOF', got '}'". `{a}`: renders.
        assert!(!ok("{a«»}", "}"));
        assert!(ok("{a«»", "}"));
        // `\frac{a}{}}`: the same error. `\frac{ab}{}`: renders.
        assert!(!ok("\\frac{a«»}{}", "}{}"));
        assert!(ok("\\frac{a«»}{}", "b"));
        // A command does not take the brace: `{\alpha}` renders.
        assert!(ok("{«\\al»}", "\\alpha"));
    }

    #[test]
    fn a_broken_suffix_does_not_suppress() {
        // `\alpha x }`: "Expected 'EOF', got '}'", as `x }` alone gives.
        assert!(ok("«\\al» x }", "\\alpha"));
        // `\alpha \foo`: "Undefined control sequence: \foo".
        assert!(ok("«\\al» \\foo", "\\alpha"));
        // Up to its broken part, what follows still counts: `{ x }` renders,
        // `{} x }}` does not.
        assert!(!ok("{«» x }}", "}"));
        // The new text itself must be read. `\foo }`: undefined.
        assert!(!ok("«\\fo» }", "\\foo"));
    }

    #[test]
    fn words_are_not_glued() {
        // `\alphax`: "Undefined control sequence". `\alpha x`: renders.
        assert!(!ok("«\\al»x", "\\alpha"));
        assert!(ok("«\\al»x", "\\alpha "));
        assert!(ok("«\\al» x", "\\alpha"));
        // `\alpha2`: renders.
        assert!(ok("«\\al»2", "\\alpha"));
        // `\alphax` again, from the other side.
        assert!(!ok("\\alpha«»", "x"));
        // `{x% }`: "Expected '}', got 'EOF'": the comment takes the brace.
        assert!(!ok("{x«» }", "%"));
        // It ends before what follows: `{x%\n}` renders.
        assert!(ok("{x«»\n}", "%"));
    }

    #[test]
    fn ranges_that_are_not_of_the_source() {
        let state = state_after("");
        assert!(!accepts(&state, "é", span(1, 2), "x"));
        assert!(!accepts(&state, "x", span(1, 0), "x"));
        assert!(!accepts(&state, "x", span(0, 2), "x"));
    }

    #[test]
    fn left_pair_before_a_right() {
        // `\left(\right) x \right)`: "Expected 'EOF', got '\right'".
        // `\left( x \right)`: renders.
        for marked in ["«\\left» x \\right)", "«\\lef» x \\right)"] {
            assert_shape(Some(Shape::Smaller), marked, "\\left(\\right)", "\\left(");
        }
        // The delimiter alone, after a typed `\left`; the results are the
        // same two.
        assert_shape(
            Some(Shape::Smaller),
            "\\left«» x \\right)",
            "(\\right)",
            "(",
        );
        // No `\right` follows: `\left(\right) x` renders (`\left( x` does
        // not).
        assert_shape(
            Some(Shape::Larger),
            "«\\lef» x",
            "\\left(\\right)",
            "\\left(",
        );
        // Nor does a whole pair count: `\left(\right) \left[ x \right]`
        // renders.
        assert_shape(
            Some(Shape::Larger),
            "«\\lef» \\left[ x \\right]",
            "\\left(\\right)",
            "\\left(",
        );
    }

    #[test]
    fn environment_name_before_its_end() {
        let larger = "aligned}  \\end{aligned}";
        // `\begin{aligned}  \end{aligned} x \end{aligned}`: "Expected 'EOF',
        // got '\end'". `\begin{aligned} x \end{aligned}`: renders.
        assert_shape(
            Some(Shape::Smaller),
            "\\begin{«al» x \\end{aligned}",
            larger,
            "aligned}",
        );
        // The auto-paired `}` is replaced; the results are the same two.
        assert_shape(
            Some(Shape::Smaller),
            "\\begin{«}» x \\end{aligned}",
            larger,
            "aligned}",
        );
        // With no `\end`, `\begin{aligned}  \end{aligned} x` renders.
        assert_shape(Some(Shape::Larger), "\\begin{«al» x", larger, "aligned}");
    }

    #[test]
    fn environment_template_before_its_end() {
        // `\begin{aligned}\end{aligned} x \end{aligned}`: "Expected 'EOF',
        // got '\end'". `\begin{aligned} x \end{aligned}`: renders.
        assert_shape(
            Some(Shape::Smaller),
            "«\\beg» x \\end{aligned}",
            "\\begin{aligned}\\end{aligned}",
            "\\begin{aligned}",
        );
        // `\begin{pmatrix}\end{pmatrix} a & b \end{pmatrix}`: "Expected
        // 'EOF', got '&'". `\begin{pmatrix} a & b \end{pmatrix}`: renders.
        assert_shape(
            Some(Shape::Smaller),
            "«\\pma» a & b \\end{pmatrix}",
            "\\begin{pmatrix}\\end{pmatrix}",
            "\\begin{pmatrix}",
        );
        // Another environment's `\end`: neither `\begin{pmatrix} a & b
        // \end{bmatrix}` ("Mismatch") nor the pair before it renders.
        assert_shape(
            None,
            "«\\pma» a & b \\end{bmatrix}",
            "\\begin{pmatrix}\\end{pmatrix}",
            "\\begin{pmatrix}",
        );
    }

    #[test]
    fn scripts_before_limits() {
        // `\sum_{}^{}\limits_{i}`: "Double subscript". `\sum\limits_{i}`:
        // renders.
        assert_shape(
            Some(Shape::Smaller),
            "«\\su»\\limits_{i}",
            "\\sum_{}^{}",
            "\\sum",
        );
    }

    #[test]
    fn the_outer_environment_keeps_the_pair() {
        // `\begin{aligned} \begin{pmatrix}\end{pmatrix} x \end{aligned}`, and
        // the same with `aligned` inside, render; without the inner `\end`
        // neither does.
        for name in ["aligned", "pmatrix"] {
            assert_shape(
                Some(Shape::Larger),
                "\\begin{aligned} «\\beg» x \\end{aligned}",
                &format!("\\begin{{{name}}}\\end{{{name}}}"),
                &format!("\\begin{{{name}}}"),
            );
        }
    }

    #[test]
    fn the_outer_left_keeps_the_pair() {
        // `\left( \left(\right) x \right)`: renders.
        // `\left( \left( x \right)`: "Expected '\right', got 'EOF'".
        assert_shape(
            Some(Shape::Larger),
            "\\left( «\\lef» x \\right)",
            "\\left(\\right)",
            "\\left(",
        );
    }

    #[test]
    fn a_refused_larger_shape_falls_back() {
        // `x^\sqrt{}`: "no arguments as superscript". `x^{\sqrt{}}`: renders.
        assert_shape(Some(Shape::Smaller), "x^«\\sq»", "\\sqrt{}", "{\\sqrt{}}");
        // `x^\sqrt`: the same error.
        assert_shape(None, "x^«\\sq»", "\\sqrt{}", "\\sqrt");
    }

    #[test]
    fn a_far_closer_is_still_seen() {
        // Some 80 tokens. `{a + … + a}}`: "Expected 'EOF', got '}'", and the
        // like for `\right` and `\end`; without the second closer each
        // renders.
        let body = ["a"; 20].join(" + ");
        for (open, closer) in [
            ("{", "}"),
            ("\\left( ", "\\right)"),
            ("\\begin{aligned} ", "\\end{aligned}"),
        ] {
            assert!(
                !ok(&format!("{open}«» {body} {closer}"), closer),
                "{closer}"
            );
            assert!(ok(&format!("{open}«» {body}"), closer), "{closer}");
        }
        // `{\left( a + … + a}`: "Expected '\right', got '}'".
        assert!(!ok(&format!("{{«» {body}}}"), "\\left("));
    }

    #[test]
    fn a_far_outer_closer_still_takes_the_smaller_shape() {
        // The results are those of the short bodies above: the larger shape
        // does not render, the smaller does.
        let body = ["a"; 20].join(" + ");
        assert_shape(
            Some(Shape::Smaller),
            &format!("«\\lef» {body} \\right)"),
            "\\left(\\right)",
            "\\left(",
        );
        for typed in ["al", "}"] {
            assert_shape(
                Some(Shape::Smaller),
                &format!("\\begin{{«{typed}» {body} \\end{{aligned}}"),
                "aligned}  \\end{aligned}",
                "aligned}",
            );
        }
    }

    #[test]
    fn the_smaller_shape_reads_through_the_whole_outer_closer() {
        // Each stops at the last token of the closer. `\left( x \right y`:
        // "Invalid delimiter: 'y'". `\begin{pmatrix} a & b \end{pm}`:
        // "Mismatch: \begin{pmatrix} matched by \end{pm}".
        assert_shape(None, "«\\lef» x \\right y", "\\left(\\right)", "\\left(");
        assert_shape(
            None,
            "«\\pma» a & b \\end{pm}",
            "\\begin{pmatrix}\\end{pmatrix}",
            "\\begin{pmatrix}",
        );
    }

    #[test]
    fn an_inner_pair_is_not_the_outer_closer() {
        // As above, after a whole pair in what follows: the same errors.
        assert_shape(
            None,
            "«\\lef» \\left[ x \\right] \\right y",
            "\\left(\\right)",
            "\\left(",
        );
        assert_shape(
            None,
            "«\\pma» \\begin{matrix} c \\end{matrix} & b \\end{pm}",
            "\\begin{pmatrix}\\end{pmatrix}",
            "\\begin{pmatrix}",
        );
    }

    /// Runs `accepts_proposal` for `‸` as the cursor, with the context's
    /// replaced range `word` bytes long and ending there.
    fn proposed(marked: &str, word: usize, proposal: &Proposal) -> bool {
        let (before, after) = marked.split_once('‸').unwrap_or_else(|| panic!("{marked}"));
        let source = [before, after].concat();
        let cursor = before.len();
        let grammar = grammar();
        let state = state_after(&source[..cursor - word]);
        let context = CompletionContext {
            source: &source,
            selection: span(cursor, cursor),
            cursor,
            replace: span(cursor - word, cursor),
            mode: MathMode::Display,
            trigger: TriggerKind::Automatic,
            max_candidates: 5,
            kind: ContextKind::Other,
            state: &state,
            grammar: &grammar,
        };
        accepts_proposal(&context, proposal)
    }

    fn proposal(start: usize, end: usize, new_text: &str, source: CandidateSource) -> Proposal {
        Proposal::new(span(start, end), new_text, source)
    }

    #[test]
    fn a_proposal_covers_the_cursor() {
        // `x \alpha`: renders.
        let at = |start, end| proposal(start, end, "\\alpha", CandidateSource::Other);
        assert!(proposed("x \\al‸", 3, &at(2, 5)));
        // Starts before the context's range, ends before the cursor, ends
        // past the source.
        assert!(!proposed("x \\al‸", 3, &at(0, 5)));
        assert!(!proposed("x \\al‸", 3, &at(2, 4)));
        assert!(!proposed("x \\al‸", 3, &at(2, 6)));
        // Inside a character.
        let split = proposal(0, 1, "x", CandidateSource::Other);
        assert!(!proposed("‸é", 0, &split));
    }

    #[test]
    fn a_proposal_may_start_inside_the_typed_word() {
        // `\alpha`: renders.
        let rest = proposal(3, 3, "pha", CandidateSource::Model);
        assert!(proposed("\\al‸", 3, &rest));
        // `\intercal\limits_0`: "Limit controls must follow a math
        // operator". `\int\limits_0`, what was typed, renders, so
        // `\intercal` is what breaks it.
        let rest = proposal(4, 4, "ercal", CandidateSource::Model);
        assert!(!proposed("\\int‸\\limits_0", 4, &rest));
    }

    #[test]
    fn a_proposals_tab_stops_are_inside_its_text() {
        // `\hat{é}`: renders (`strict: 'ignore'`).
        let stops = |start, end| {
            proposal(0, 3, "\\hat{é}", CandidateSource::Other)
                .with_tab_stops(vec![TabStop::new(1, span(start, end))])
        };
        assert!(proposed("\\ha‸", 3, &stops(5, 7)));
        assert!(proposed("\\ha‸", 3, &stops(8, 8)));
        assert!(!proposed("\\ha‸", 3, &stops(5, 9)));
        assert!(!proposed("\\ha‸", 3, &stops(6, 7)));
        assert!(!proposed("\\ha‸", 3, &stops(7, 5)));
    }

    #[test]
    fn a_guess_must_extend_what_was_typed() {
        // `\alpha`, `\beta` and `x \beta` render.
        for source in [CandidateSource::Memory, CandidateSource::Model] {
            assert!(proposed("\\al‸", 3, &proposal(0, 3, "\\alpha", source)));
            assert!(!proposed("\\al‸", 3, &proposal(0, 3, "\\beta", source)));
            // Nothing typed is replaced.
            assert!(proposed("x ‸", 0, &proposal(2, 2, "\\beta", source)));
        }
        let other = proposal(0, 3, "\\beta", CandidateSource::Other);
        assert!(proposed("\\al‸", 3, &other));
    }

    #[test]
    fn a_proposal_has_no_blocked_or_denied_command() {
        let at = |text: &str, source| proposal(0, 0, text, source);
        // `\def\a{x}` renders, so only a model is refused it.
        assert!(proposed(
            "‸",
            0,
            &at("\\def\\a{x}", CandidateSource::Memory)
        ));
        assert!(!proposed(
            "‸",
            0,
            &at("\\def\\a{x}", CandidateSource::Model)
        ));
        assert!(!proposed("‸", 0, &at("\\url{a}", CandidateSource::Model)));
        assert!(!proposed("‸", 0, &at("\\verb|a|", CandidateSource::Model)));
        let blocked = katex_catalog::commands()
            .iter()
            .filter(|c| c.blocked.is_some());
        for command in blocked {
            let other = at(command.name, CandidateSource::Other);
            assert!(!proposed("‸", 0, &other), "{}", command.name);
        }
        // What the user typed is not held against it.
        let append = proposal(8, 8, "x", CandidateSource::Model);
        assert!(proposed("\\def\\a{y‸", 8, &append));
    }

    #[test]
    fn a_proposal_passes_steps_one_and_two() {
        // `\sum_{}_{i}`: "Double subscript".
        let double = proposal(0, 3, "\\sum_{}", CandidateSource::Model);
        assert!(!proposed("\\su‸_{i}", 3, &double));
        // `{a}}`: "Expected 'EOF', got '}'".
        let brace = proposal(2, 2, "}", CandidateSource::Model);
        assert!(!proposed("{a‸}", 0, &brace));
        // Step 3 is not for proposals: `\left(\right) x \right)` does not
        // render, and neither does the source without the pair.
        let pair = proposal(0, 4, "\\left(\\right)", CandidateSource::Other);
        assert!(proposed("\\lef‸ x \\right)", 4, &pair));
    }

    #[test]
    fn a_shared_walk_answers_each_length_asked_for() {
        // `{` reads the first `}`, which the baseline refuses, so the two
        // never converge and the walk itself answers.
        let source = ["\\al", &" a".repeat(100), " } }"].concat();
        let state = state_after("");
        let check = Validator::new(&state, &source, span(0, 3)).unwrap_or_else(|| panic!("range"));
        let applied = check
            .site
            .read("{", |_| true)
            .unwrap_or_else(|| panic!("a group"));
        let all = check.site.reach_in_step(&applied, usize::MAX);
        assert!(all.1 && all.0 > 64);
        for target in [8, usize::MAX, 70, usize::MAX, 3] {
            let expected = check.site.reach_in_step(&applied, target);
            assert_eq!(check.reach(&applied, target), expected, "{target}");
        }
    }

    #[test]
    fn a_percent_does_not_skip_step_two_for_the_smaller_shape() {
        let source = concat!(
            r"\url{a%b}\left(\alp\approxeqha _\begin{aligned}\middle|\begin{aligned}x + {",
            "\n",
            r"\begin{matrix}\%\hline",
        );
        let state = state_after(&source[..5]);
        assert_eq!(
            choose_shape(&state, source, span(5, 5), "a", "matrix}"),
            None
        );
    }

    // Section 8 as it is written, with every state read from the start: what
    // the shared walks, the barrier and the early ends are compared with.

    /// [`Validator::fits`] with the source read to the closer and no earlier
    /// end.
    fn plain_fits(check: &Validator<'_>, applied: &GrammarState, text: &str) -> bool {
        let site = &check.site;
        let unlined = |closer: &super::Closer<'_>| closer.line.as_ref().map(|l| l.expected.clone());
        if !check.fits(applied, text) {
            return false;
        }
        let Some(closer) = site.closer_of_the_word() else {
            return true;
        };
        unlined(&closer).is_none_or(|expected| {
            let mut state = applied.clone();
            let mut at = site.end;
            while let Some(token) = next_token(&site.source[..closer.end], at, state.lex_mode()) {
                if state.feed(token.terminal()).is_err() {
                    return false;
                }
                at = token.span.end as usize;
            }
            state == expected
        })
    }

    /// Whether the whole of `source` reads from the start, with the macros
    /// of `state`.
    fn plain_reads(state: &GrammarState, source: &str) -> bool {
        super::reads_to(&state.reread("").0, source, 0)
    }

    /// Where the source reads as it stands, the whole edited source is read;
    /// otherwise step 2.
    fn plain_holds(
        check: &Validator<'_>,
        applied: &GrammarState,
        text: &str,
        window: usize,
    ) -> bool {
        let site = &check.site;
        let follows = if plain_reads(&site.state, site.source) {
            let edited = [&site.source[..site.start], text, &site.source[site.end..]].concat();
            plain_reads(&site.state, &edited)
        } else {
            site.keeps_in_step(applied, window)
        };
        follows && plain_fits(check, applied, text)
    }

    fn plain_accepts(check: &Validator<'_>, new_text: &str) -> bool {
        check
            .site
            .read(new_text, |_| true)
            .is_some_and(|applied| plain_holds(check, &applied, new_text, window(new_text)))
    }

    fn plain_shape(check: &Validator<'_>, larger: &str, smaller: &str) -> Option<Shape> {
        let site = &check.site;
        let small = site.read(smaller, |_| true);
        let large = site.read(larger, |_| true);
        let window = window(larger).max(window(smaller));
        let holds = |applied: &GrammarState, text: &str| plain_holds(check, applied, text, window);
        let Some(large) = large.filter(|large| holds(large, larger)) else {
            return small
                .filter(|small| holds(small, smaller))
                .map(|_| Shape::Smaller);
        };
        let Some(small) = small else {
            return Some(Shape::Larger);
        };
        let reached = site.reach_in_step(&large, window).0;
        let reach = site.reach_in_step(&small, window).0;
        if let Some((kind, name)) = written_closer(larger, smaller) {
            let outer = check.unclaimed(kind);
            if let Some(outer) = outer.filter(|o| reached < o.through.min(window)) {
                let broken_before = reach <= outer.index && outer.name == name;
                let read = reach >= outer.through.min(window) || broken_before;
                return (holds(&small, smaller) && read).then_some(Shape::Smaller);
            }
        }
        if reach <= reached {
            return Some(Shape::Larger);
        }
        let through = unmatched_closers(site.source, site.end)
            .iter()
            .find(|u| matches!(u.kind, Kind::Right | Kind::End))
            .filter(|u| u.index < window)
            .map_or(0, |u| u.through.min(window));
        (holds(&small, smaller) && reach >= through).then_some(Shape::Smaller)
    }

    /// A small seeded generator (xorshift).
    struct Random(u64);

    impl Random {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 % n.max(1) as u64).unwrap_or(0)
        }

        fn of<'a>(&mut self, list: &[&'a str]) -> &'a str {
            list[self.below(list.len())]
        }
    }

    const PIECES: [&str; 49] = [
        "a",
        " ",
        "x + ",
        "{",
        "}",
        "^",
        "_",
        "&",
        "\\\\",
        "$",
        "[",
        "]",
        "\\alpha ",
        "\\frac",
        "\\sqrt",
        "\\left(",
        "\\right)",
        "\\begin{aligned}",
        "\\end{aligned}",
        "\\begin{matrix}",
        "\\end{matrix}",
        "\\end{pmatrix}",
        "\\sum",
        "\\limits",
        "\\text{",
        "\\over ",
        "%",
        "\n",
        "\\url{a%b}",
        "\\%",
        "\\def\\a{x}",
        "\\a ",
        "\\begingroup",
        "\\endgroup",
        "\\middle|",
        "\\right.",
        "é𝑥",
        "\\hline",
        "\\verb|a|",
        "\\char65",
        "\\left",
        "\\foo ",
        "x^ ",
        "\\begin{cases}",
        "\\begin{equation}",
        "\\begin{CD}",
        "\\end{equation}",
        "\\cr ",
        "\\tag{1}",
    ];

    const TEXTS: [&str; 44] = [
        "",
        "a",
        "}",
        "{}",
        "]",
        "$",
        "&",
        "\\alpha",
        "\\alpha ",
        "\\frac{}{}",
        "\\sqrt",
        "{\\sqrt{}}",
        "\\sum_{}^{}",
        "\\sum",
        "\\left(\\right)",
        "\\left(",
        "(\\right)",
        "(",
        "\\right)",
        "\\begin{aligned}\\end{aligned}",
        "\\begin{aligned}",
        "\\begin{pmatrix}",
        "\\begin{pmatrix}  \\end{pmatrix}",
        "aligned}  \\end{aligned}",
        "aligned}",
        "matrix}",
        "\\end{aligned}",
        "\\le",
        "\\leq",
        "\\text{}",
        "\\over",
        "\\url{",
        "%",
        "\\def\\b{y}",
        "\\left",
        "\\right",
        "\\rightarrow",
        "\\end",
        "\\endgroup",
        "\\begin{cases}",
        "\\begin{equation}",
        "\\begin{CD}",
        "\\begin{array}{c}",
        "pmatrix}  \\end{pmatrix}",
    ];

    /// Whether a proposal for the selection `range` of `source` is offered, as
    /// the engine asks: the state is recovered from what it refused.
    fn proposed_over(source: &str, range: (usize, usize), new_text: &str) -> bool {
        let (start, end) = range;
        let (state, clean, _) = read_with(&source[..start], &[]);
        let grammar = grammar();
        let context = CompletionContext {
            source,
            selection: span(start, end),
            cursor: end,
            replace: span(start, end),
            mode: MathMode::Display,
            trigger: TriggerKind::Automatic,
            max_candidates: 5,
            kind: ContextKind::Other,
            state: &state,
            grammar: &grammar,
        };
        let proposal = proposal(start, end, new_text, CandidateSource::Other);
        Validator::new(&state, source, context.replace)
            .is_some_and(|v| v.with_prefix(clean).accepts_proposal(&context, &proposal))
    }

    #[test]
    fn a_range_before_a_combining_mark_is_read_with_the_character_that_takes_it() {
        // `e\u{301}\Lambda` renders; a control word before the mark leaves it
        // alone, which does not.
        let source = "e\u{301}\\Lambda";
        assert!(!proposed_over(source, (1, 1), "\\alpha"));
        assert!(!proposed_over(source, (0, 1), "\\alpha"));
        assert!(!proposed_over("e\u{301}\u{302}x", (3, 3), "\\alpha"));
        // `\alpha e\u{301}\Lambda` renders, and so does `e\u{302}\Lambda`.
        assert!(proposed_over(source, (0, 0), "\\alpha "));
        assert!(proposed_over(source, (1, 3), "\u{302}"));
        // `\alpha\u{301}` does not render: after a control word the mark is
        // alone, and the range before it splits nothing.
        assert!(!proposed_over("\\alpha\u{301}", (6, 6), "x"));
    }

    #[test]
    fn a_selection_after_a_lone_backslash_is_read_with_it() {
        // `\beta+1` and `\ ` render.
        assert!(proposed_over("\\alpha+1", (1, 8), "beta+1"));
        assert!(proposed_over("\\Big(", (1, 5), " "));
        // `\]`, `\[1]` and `a^\\let...` do not.
        assert!(!proposed_over("\\(x\\)", (1, 5), "]"));
        assert!(!proposed_over("\\(x\\)", (1, 5), "[1]"));
        assert!(!proposed_over("a^\\left(b\\right)", (3, 9), "\\let"));
    }

    #[test]
    fn a_range_that_ends_inside_a_word_keeps_no_walk() {
        // `\left t(x\right)`: "Invalid delimiter: 't'". The range is `\lef`.
        let source = "\\left(x\\right)";
        let state = state_after("");
        let check = Validator::new(&state, source, span(0, 4)).unwrap_or_else(|| panic!("range"));
        let applied = check.site.read("\\left ", |_| true);
        let applied = applied.unwrap_or_else(|| panic!("a \\left"));
        // `\\left(t(x\\right)` renders.
        assert!(check.accepts("\\left("));
        assert!(!check.reads_all(&applied));
    }

    #[test]
    fn a_walk_that_takes_another_name_has_not_come_to_the_baseline() {
        let state = state_after("");
        // Whether the first and then the second new text read all that
        // follows the range, `\\begin{…}`, of `source`.
        let reads = |source: &str, first: &str, second: &str| {
            let check = Validator::new(&state, source, span(0, 14));
            let check = check.unwrap_or_else(|| panic!("range"));
            [first, second].map(|text| {
                let applied = check.site.read(text, |_| true);
                check.reads_all(&applied.unwrap_or_else(|| panic!("{text}")))
            })
        };
        // `\\begin{pmatrix} x … \\end{matrix}`: "Mismatch".
        let source = ["\\begin{matrix}", &" x".repeat(100), " \\end{matrix}"].concat();
        let both = reads(&source, "\\begin{matrix}", "\\begin{pmatrix}");
        assert_eq!(both, [true, false]);
        // The subscript keeps the candidate's state apart from the source's
        // for some tokens.
        let both = reads(&source, "\\begin{matrix}y_", "\\begin{pmatrix}y_");
        assert_eq!(both, [true, false]);
        // Only `gather` takes a second tag.
        let source = "\\begin{gather} \\tag{1} x \\\\ \\tag{2}";
        let both = reads(source, "\\begin{gather}", "\\begin{matrix}");
        assert_eq!(both, [true, false]);
    }

    /// Walks of environments that are read alike up to an `\end`, or for
    /// good, are shared, and no others.
    #[test]
    fn walks_of_environments_answer_as_the_plain_reading_does() {
        let many = "x ".repeat(100);
        let rests = [
            "\\tag{1}".to_owned(),
            "x \\\\ y".to_owned(),
            "x \\cr y".to_owned(),
            "x & y".to_owned(),
            "\\begin{split} a \\end{split}".to_owned(),
            format!("{many}\\end{{pmatrix}}"),
            format!("{many}\\\\ {many}\\end{{cases}} {many}"),
            format!("{many}& y \\end{{aligned}}"),
            format!("{many}\\over y \\end{{CD}}"),
        ];
        let begins: Vec<String> = katex_catalog::environments()
            .iter()
            .map(|e| format!("\\begin{{{}}}", e.name))
            .collect();
        let state = state_after("");
        for rest in &rests {
            let source = format!(" {rest}");
            for first in &begins {
                let check = Validator::new(&state, &source, span(0, 0));
                let check = check.unwrap_or_else(|| panic!("range"));
                check.accepts(first);
                for text in &begins {
                    let expected = plain_accepts(&check, text);
                    assert_eq!(
                        check.accepts(text),
                        expected,
                        "{first} then {text} before {rest}"
                    );
                }
            }
        }
    }

    /// Environments that differ in their rules and columns are walked as one
    /// only up to the first token that asks which is open.
    #[test]
    fn walks_part_at_the_token_that_asks_for_the_environment() {
        let many = "x ".repeat(70);
        let asking = [
            "& y",
            "& y & z",
            "& y & z & w",
            "\\\\ y",
            "\\cr y",
            "\\newline y",
            "\\hline",
            "\\\\ \\hline",
            "\\tag{1} \\\\ \\tag{2}",
            "\\end{array}",
            "\\end{matrix}",
            "{a & b}",
        ];
        let begins = [
            "\\begin{matrix}",
            "\\begin{pmatrix}",
            "\\begin{cases}",
            "\\begin{aligned}",
            "\\begin{gathered}",
            "\\begin{gather}",
            "\\begin{equation}",
            "\\begin{split}",
            "\\begin{array}{c}",
            "\\begin{array}{cc}",
            "\\begin{array}{ccc}",
            "\\begin{subarray}{c}",
            "\\begin{smallmatrix}",
            "\\begin{CD}",
        ];
        let state = state_after("");
        for tail in asking {
            for rest in [tail.to_owned(), format!("{many}{tail}")] {
                let source = format!(" {rest}");
                for first in begins {
                    let check = Validator::new(&state, &source, span(0, 0));
                    let check = check.unwrap_or_else(|| panic!("range"));
                    for text in [first].into_iter().chain(begins) {
                        let Some(applied) = check.site.read(text, |_| true) else {
                            continue;
                        };
                        let plain = !check.site.reach_in_step(&applied, usize::MAX).1;
                        assert_eq!(
                            check.reads_all(&applied),
                            plain,
                            "{first} then {text} before {rest}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_macro_is_refused_where_the_rest_needs_the_budget_it_takes() {
        let (mut accepted, mut refused) = (0, 0);
        for calls in 0..1100 {
            let source = ["x ", &"\\dots ".repeat(calls)].concat();
            let state = state_after("");
            if !plain_reads(&state, &source) {
                break;
            }
            for text in ["\\colon ", "\\dots ", "y"] {
                let edited = [text, &source[1..]].concat();
                let expected = plain_reads(&state, &edited);
                assert_eq!(
                    accepts(&state, &source, span(0, 1), text),
                    expected,
                    "{calls} {text}"
                );
                if expected {
                    accepted += 1;
                } else {
                    refused += 1;
                }
            }
        }
        assert!(accepted > 100 && refused > 0, "{accepted} {refused}");
    }

    #[test]
    fn a_walk_is_not_shared_where_a_definition_tells_environments_apart() {
        // `y` cannot be defined inside `array`, whose name has it.
        let source = "x \\futurelet y";
        let state = state_after("x ");
        let check = Validator::new(&state, source, span(2, 2)).unwrap_or_else(|| panic!("range"));
        for text in ["\\begin{pmatrix}", "\\begin{array}{c}"] {
            assert_eq!(check.accepts(text), plain_accepts(&check, text), "{text}");
        }
    }

    #[test]
    fn a_macro_is_judged_as_the_plain_reading_judges_it() {
        // A macro's call is counted, so its state is never the baseline's.
        for after in ["x y z w", "x y } z", "x \\over y", "x \\dots y \\ne z"] {
            let source = format!("{{{after}}}");
            let state = state_after("{");
            let check = Validator::new(&state, &source, span(1, 1)).unwrap_or_else(|| panic!());
            for text in ["\\colon", "\\choose", "\\clap{}", "\\dots", "\\copyright"] {
                assert_eq!(
                    check.accepts(text),
                    plain_accepts(&check, text),
                    "{after} {text}"
                );
            }
        }
    }

    #[test]
    fn walks_that_meet_answer_as_the_plain_reading_does() {
        // `pmatrix*` opens at the first token after its name, and from there
        // reads as `pmatrix` does.
        for after in [" x y z w", " x & y \\\\ z", " x y } z w", " x y \\right) z"] {
            let source = format!("a {after} &");
            let state = state_after("a ");
            let check = Validator::new(&state, &source, span(2, 2)).unwrap_or_else(|| panic!());
            for text in ["\\begin{pmatrix}", "\\begin{pmatrix*}", "\\begin{matrix}"] {
                assert_eq!(
                    check.accepts(text),
                    plain_accepts(&check, text),
                    "{after} {text}"
                );
            }
        }
    }

    fn corpus() -> Vec<String> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/corpus.jsonl");
        let rows = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}"));
        rows.lines()
            .filter_map(|line| {
                let row: serde_json::Value = serde_json::from_str(line).ok()?;
                row["source"].as_str().map(str::to_owned)
            })
            .collect()
    }

    /// One validator answers many questions, so that what it keeps from one
    /// is used in the next.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn the_shared_baseline_answers_as_the_plain_reading_does() {
        let corpus = corpus();
        assert!(corpus.len() > 2000);
        let mut random = Random(0x9e37_79b9_7f4a_7c15);
        let (mut accepted, mut refused, mut shapes) = (0, 0, [0; 3]);
        let mut strict = 0;
        let mut others = 0;
        for round in 0..6000 {
            // A formula of the corpus, pieces, or one inside the other.
            let mut source = String::new();
            for _ in 0..random.below(if round % 3 == 0 { 120 } else { 16 }) {
                source.push_str(random.of(&PIECES));
            }
            if round % 2 == 0 {
                let formula = &corpus[random.below(corpus.len())];
                let mut at = random.below(source.len() + 1);
                while !source.is_char_boundary(at) {
                    at -= 1;
                }
                source.insert_str(at, formula);
            }
            let boundaries: Vec<usize> = source
                .char_indices()
                .map(|(i, _)| i)
                .chain([source.len()])
                .collect();
            let mut start = random.below(boundaries.len());
            let mut end = (start + random.below(3) * random.below(4)).min(boundaries.len() - 1);
            (start, end) = (boundaries[start], boundaries[end]);
            // Often a whole command word, for the rules of section 15.
            let words: Vec<usize> = source.match_indices('\\').map(|(i, _)| i).collect();
            if round % 5 < 2 && !words.is_empty() {
                start = words[random.below(words.len())];
                let letters = source[start + 1..]
                    .bytes()
                    .take_while(u8::is_ascii_alphabetic);
                end = start + 1 + letters.count();
            }
            // Some with macros of the host, which the text may or may not name.
            let macros = [
                Macro::new("\\RR", "\\mathbb{R}"),
                Macro::new("\\shut", "\\end{matrix}"),
            ];
            let host = if round % 4 < 2 { &macros[..] } else { &[] };
            if round % 8 == 0 {
                source.push_str("\\shut ");
                start = start.min(source.len());
                end = end.min(source.len());
            }
            let (state, clean, commented) = read_with(&source[..start], host);
            // The engine takes no range there (design section 5.2).
            if commented {
                continue;
            }
            let Some(shared) = Validator::new(&state, &source, span(start, end)) else {
                panic!("{source:?} {start} {end}");
            };
            let shared = shared.with_prefix(clean);
            let grammar = grammar();
            let context = CompletionContext {
                source: &source,
                selection: span(end, end),
                cursor: end,
                replace: span(start, end),
                mode: MathMode::Display,
                trigger: TriggerKind::Automatic,
                max_candidates: 5,
                kind: ContextKind::Other,
                state: &state,
                grammar: &grammar,
            };
            // Ranges that cover the cursor, from the context's start on.
            let ranges: Vec<(usize, usize)> = (0..3)
                .map(|_| {
                    let from: Vec<usize> = boundaries
                        .iter()
                        .copied()
                        .filter(|&b| (start..=end).contains(&b))
                        .collect();
                    let to: Vec<usize> = boundaries
                        .iter()
                        .copied()
                        .filter(|&b| b >= end)
                        .take(12)
                        .collect();
                    (from[random.below(from.len())], to[random.below(to.len())])
                })
                .collect();
            for _ in 0..4 {
                let (from, to) = ranges[random.below(ranges.len())];
                // Blocked commands are refused to every provider.
                let text = random.of(&TEXTS);
                if text.starts_with("\\url") {
                    continue;
                }
                let other = proposal(from, to, text, CandidateSource::Other);
                let fresh = Validator::after(&state, &source, context.replace.start, other.replace)
                    .unwrap_or_else(|| panic!("{source:?} {from}..{to}"))
                    .with_prefix(clean);
                let expected = plain_accepts(&fresh, text);
                let offered = shared.accepts_proposal(&context, &other);
                let case = || format!("{source:?} {start}..{end} {from}..{to} {text:?}");
                if text == "%" {
                    assert!(expected || !offered, "{}", case());
                } else {
                    assert_eq!(offered, expected, "{}", case());
                }
                others += usize::from(offered);
            }
            strict += usize::from(plain_reads(&state, &source));
            for _ in 0..12 {
                let (larger, smaller) = (random.of(&TEXTS), random.of(&TEXTS));
                let case = || format!("{source:?} {start}..{end} {larger:?} {smaller:?}");
                let expected = plain_accepts(&shared, larger);
                // What follows a comment is read again, its newline too, so
                // the validator may refuse a comment that reads.
                if larger == "%" {
                    assert!(expected || !shared.accepts(larger), "{}", case());
                } else {
                    assert_eq!(shared.accepts(larger), expected, "{}", case());
                }
                if expected {
                    accepted += 1;
                } else {
                    refused += 1;
                }
                let expected = plain_shape(&shared, larger, smaller);
                if larger != "%" && smaller != "%" {
                    assert_eq!(shared.choose_shape(larger, smaller), expected, "{}", case());
                }
                shapes[match expected {
                    Some(Shape::Larger) => 0,
                    Some(Shape::Smaller) => 1,
                    None => 2,
                }] += 1;
                if let Some(applied) = shared.site.read(larger, |_| true) {
                    let all = !shared.site.reach_in_step(&applied, usize::MAX).1;
                    assert_eq!(shared.reads_all(&applied), all, "{}", case());
                }
            }
        }
        // Every answer is met often.
        assert!(accepted > 1000 && refused > 1000, "{accepted} {refused}");
        assert!(shapes.iter().all(|&n| n > 500), "{shapes:?}");
        assert!(others > 1000, "{others}");
        // Both rules of section 15 are met often.
        assert!((500..5500).contains(&strict), "{strict}");
    }
}
