//! The decoder mask over a fixed vocabulary (design section 7).

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::sync::Arc;

use katex_catalog::{
    ArgType, Command, character_glyph_gaps, character_macro, command_glyph_gaps, commands,
    is_delimiter, is_function_character,
};

use super::apply::apply;
use super::args::{self, Slot};
use super::check::check;
use super::types::{Call, Ctx, Definition, Frame, Key, Meaning, ScriptKind, Tok};
use super::{Grammar, GrammarState, Mode, Strictness, defs, expr, macros, script};
use crate::{CmdId, Terminal, TokenKind, next_token};

/// Tokens of more terminals are read one by one instead of through the trie,
/// which bounds its depth.
const MAX_TRIE_DEPTH: usize = 32;

/// Commands that the grammar treats by name, so each is a shape of its own.
/// The equivalence test (`tests/mask.rs`) finds one that is missing.
const BY_NAME: [&str; 31] = [
    "\\(",
    "\\)",
    "\\@char",
    "\\\\",
    "\\begin",
    "\\bgroup",
    "\\cdots",
    "\\char",
    "\\cr",
    "\\dots",
    "\\dotsb",
    "\\dotsc",
    "\\dotsm",
    "\\dotso",
    "\\egroup",
    "\\end",
    "\\hdashline",
    "\\hline",
    "\\left",
    "\\limits",
    "\\middle",
    "\\mod",
    "\\newline",
    "\\nolimits",
    "\\pmod",
    "\\pod",
    "\\relax",
    "\\right",
    "\\rq",
    "\\tag",
    "\\|",
];

/// The commands a decoder must never write. Closers need none of the default
/// ones, unless the user has typed them already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DenySet {
    names: BTreeSet<String>,
}

impl Default for DenySet {
    /// Definitions, `\href`, `\url`, `\includegraphics`, `\verb` and the
    /// commands that the catalog blocks.
    fn default() -> Self {
        let blocked = commands()
            .iter()
            .filter(|c| c.blocked.is_some() || defs::kind(c.name).is_some())
            .map(|c| c.name);
        let mut set = Self::empty();
        for name in blocked.chain(["\\href", "\\url", "\\includegraphics", "\\verb"]) {
            set.insert(name);
        }
        set
    }
}

impl DenySet {
    /// Denies nothing.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            names: BTreeSet::new(),
        }
    }

    /// Denies a command by its name, with the backslash. `\verb` stands for
    /// every `\verb|...|`.
    pub fn insert(&mut self, name: &str) {
        self.names.insert(name.to_owned());
    }

    /// Allows a command again.
    pub fn remove(&mut self, name: &str) {
        self.names.remove(name);
    }

    /// Whether the command is denied.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    fn denies(&self, terminal: Terminal<'_>) -> bool {
        let name = match terminal {
            Terminal::Command(id) => id.command().name,
            Terminal::Name(name) => name,
            Terminal::ControlSpace => "\\ ",
            Terminal::Verb { .. } | Terminal::OpenVerb { .. } => "\\verb",
            _ => return false,
        };
        self.contains(name)
    }
}

/// Why a token cannot be part of a vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BadTokenKind {
    /// The empty string.
    Empty,
    /// It starts with a combining mark (U+0300 to U+036F).
    LeadingMark,
    /// It ends in a `\` or in an unknown control word.
    PartialControlWord,
}

/// A token that [`Vocabulary::new`] refuses.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BadToken {
    /// Its index in the vocabulary.
    pub id: usize,
    /// Its text.
    pub token: String,
    /// What is wrong with it.
    pub kind: BadTokenKind,
}

/// The tokens that break the tokenizer contract.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct VocabError {
    /// All of them, by id.
    pub tokens: Vec<BadToken>,
}

impl fmt::Display for VocabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} tokens cannot be masked:", self.tokens.len())?;
        for bad in self.tokens.iter().take(8) {
            write!(f, " {} {:?} ({:?})", bad.id, bad.token, bad.kind)?;
        }
        Ok(())
    }
}

impl std::error::Error for VocabError {}

/// The tokens that may follow, one bit for each id. Reuse one value: it keeps
/// its memory between calls of [`Vocabulary::mask`].
#[derive(Clone, Debug, Default)]
pub struct TokenMask {
    words: Vec<u64>,
    len: usize,
    /// The states along a token of several terminals.
    scratch: Vec<GrammarState>,
}

impl TokenMask {
    /// Whether the token may follow.
    #[must_use]
    pub fn allowed(&self, id: usize) -> bool {
        self.words
            .get(id / 64)
            .is_some_and(|word| word >> (id % 64) & 1 == 1)
    }

    /// The size of the vocabulary.
    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the vocabulary has no token.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// How many tokens may follow.
    #[must_use]
    pub fn count(&self) -> usize {
        self.words.iter().map(|w| w.count_ones() as usize).sum()
    }

    /// The ids that may follow, in order.
    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.words.iter().enumerate().flat_map(|(at, &word)| {
            std::iter::successors((word != 0).then_some(word), |w| {
                Some(w & (w - 1)).filter(|&w| w != 0)
            })
            .map(move |w| at * 64 + w.trailing_zeros() as usize)
        })
    }

    fn set(&mut self, id: usize) {
        if let Some(word) = self.words.get_mut(id / 64) {
            *word |= 1 << (id % 64);
        }
    }
}

/// A terminal that the vocabulary keeps.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Owned {
    Plain(Terminal<'static>),
    Name(Box<str>),
    Char(char, Box<str>),
}

impl Owned {
    fn new(terminal: Terminal<'_>) -> Self {
        match terminal {
            Terminal::Name(name) => Self::Name(name.into()),
            Terminal::Char { c, marks: "" } => Self::Plain(Terminal::Char { c, marks: "" }),
            Terminal::Char { c, marks } => Self::Char(c, marks.into()),
            Terminal::Command(id) => Self::Plain(Terminal::Command(id)),
            Terminal::BeginGroup => Self::Plain(Terminal::BeginGroup),
            Terminal::EndGroup => Self::Plain(Terminal::EndGroup),
            Terminal::Sup => Self::Plain(Terminal::Sup),
            Terminal::Sub => Self::Plain(Terminal::Sub),
            Terminal::Amp => Self::Plain(Terminal::Amp),
            Terminal::Hash => Self::Plain(Terminal::Hash),
            Terminal::Space => Self::Plain(Terminal::Space),
            Terminal::ControlSpace => Self::Plain(Terminal::ControlSpace),
            Terminal::Comment { terminated } => Self::Plain(Terminal::Comment { terminated }),
            Terminal::Verb {
                terminated,
                drawable,
            } => Self::Plain(Terminal::Verb {
                terminated,
                drawable,
            }),
            Terminal::LoneBackslash => Self::Plain(Terminal::LoneBackslash),
            Terminal::Invalid => Self::Plain(Terminal::Invalid),
            Terminal::OpenVerb {
                delimiter,
                drawable,
            } => Self::Plain(Terminal::OpenVerb {
                delimiter,
                drawable,
            }),
        }
    }

    fn terminal(&self) -> Terminal<'_> {
        match self {
            Self::Plain(terminal) => *terminal,
            Self::Name(name) => Terminal::Name(name),
            Self::Char(c, marks) => Terminal::Char { c: *c, marks },
        }
    }
}

/// A node of the trie of terminal sequences.
#[derive(Clone, Debug)]
struct Node {
    terminal: Owned,
    /// The tokens that end here.
    ids: Vec<usize>,
    children: Vec<usize>,
}

/// The terminal sequences of tokens, sharing their prefixes, so that a refused
/// terminal drops every token under it.
#[derive(Clone, Debug, Default)]
struct Trie {
    nodes: Vec<Node>,
    roots: Vec<usize>,
    edges: HashMap<(Option<usize>, Owned), usize>,
}

impl Trie {
    fn insert(&mut self, terminals: impl Iterator<Item = Owned>, id: usize) {
        let mut parent = None;
        for terminal in terminals {
            let next = self.nodes.len();
            let node = *self.edges.entry((parent, terminal.clone())).or_insert(next);
            if node == next {
                self.nodes.push(Node {
                    terminal,
                    ids: Vec::new(),
                    children: Vec::new(),
                });
                match parent {
                    Some(parent) => self.nodes[parent].children.push(node),
                    None => self.roots.push(node),
                }
            }
            parent = Some(node);
        }
        if let Some(node) = parent {
            self.nodes[node].ids.push(id);
        }
    }
}

/// Tokens that are one command, or one command and its `{`, which `check`
/// cannot tell apart.
#[derive(Clone, Debug)]
struct Shape {
    brace: bool,
    members: Vec<(CmdId, usize)>,
}

/// A vocabulary prepared for masking.
///
/// # The tokenizer contract
///
/// A vocabulary token must read as whole terminals on its own, so a model
/// tokenizer has to keep every control word (`\frac`, `\alpha`) in one token.
/// [`Vocabulary::new`] refuses an empty token, one that starts with a
/// combining mark (it would join the character before it) and one that ends
/// in a `\` or in a control word that names no command and no host macro
/// (such as `\fr`). Space tokens are fine.
///
/// The mask is about terminals. To turn chosen ids into source text, append
/// them with [`Vocabulary::push`], which keeps a control word apart from a
/// letter that follows, and advance the state with
/// [`feed_source`](super::feed_source) on [`Vocabulary::token`].
#[derive(Clone, Debug)]
pub struct Vocabulary {
    grammar: Arc<Grammar>,
    deny: DenySet,
    tokens: Vec<Box<str>>,
    shapes: Vec<Shape>,
    /// Every token that is not one command, terminal by terminal.
    exact: Trie,
    /// The same, with each character replaced by one that `check` cannot
    /// tell from it, so that tokens such as `ab` and `cd` are one path.
    merged: Trie,
    /// Tokens that are lexed against the state: those with a `%`, whose
    /// meaning depends on it, and very long ones.
    lexed: Vec<usize>,
}

impl Vocabulary {
    /// Prepares `tokens`, whose ids are their indexes, with the default
    /// [`DenySet`].
    ///
    /// # Errors
    ///
    /// Every token that breaks the [tokenizer contract](Vocabulary).
    pub fn new(grammar: &Arc<Grammar>, tokens: &[&str]) -> Result<Self, VocabError> {
        Self::with_deny(grammar, tokens, DenySet::default())
    }

    /// [`new`](Self::new) with another deny set.
    ///
    /// # Errors
    ///
    /// Every token that breaks the [tokenizer contract](Vocabulary).
    pub fn with_deny(
        grammar: &Arc<Grammar>,
        tokens: &[&str],
        deny: DenySet,
    ) -> Result<Self, VocabError> {
        let bad: Vec<BadToken> = tokens
            .iter()
            .enumerate()
            .filter_map(|(id, &token)| {
                Some(BadToken {
                    id,
                    token: token.to_owned(),
                    kind: fault(grammar, token)?,
                })
            })
            .collect();
        if !bad.is_empty() {
            return Err(VocabError { tokens: bad });
        }
        let mut vocabulary = Self {
            grammar: Arc::clone(grammar),
            deny,
            tokens: tokens.iter().map(|&t| t.into()).collect(),
            shapes: Vec::new(),
            exact: Trie::default(),
            merged: Trie::default(),
            lexed: Vec::new(),
        };
        let mut kinds = Kinds::default();
        for (id, token) in tokens.iter().enumerate() {
            vocabulary.add(id, token, &mut kinds);
        }
        Ok(vocabulary)
    }

    /// Files one token under the way it is evaluated. A token that can never
    /// be written is filed nowhere.
    fn add(&mut self, id: usize, token: &str, kinds: &mut Kinds) {
        if token.contains('%') {
            self.lexed.push(id);
            return;
        }
        let mut terminals = Vec::new();
        let mut at = 0;
        while let Some(found) = next_token(token, at, false) {
            let terminal = found.terminal();
            let never = matches!(
                terminal,
                Terminal::LoneBackslash
                    | Terminal::Invalid
                    | Terminal::Verb {
                        terminated: false,
                        ..
                    }
                    | Terminal::OpenVerb { .. }
            );
            if never || self.deny.denies(terminal) {
                return;
            }
            terminals.push(terminal);
            at = found.span.end as usize;
        }
        match terminals[..] {
            [Terminal::Command(command)] => self.group(kinds, command, false, id),
            [Terminal::Command(command), Terminal::BeginGroup] => {
                self.group(kinds, command, true, id);
            }
            _ if terminals.len() > MAX_TRIE_DEPTH => self.lexed.push(id),
            _ => {
                self.exact
                    .insert(terminals.iter().map(|&t| Owned::new(t)), id);
                let strictness = self.grammar.strictness;
                self.merged.insert(
                    terminals.iter().map(|&t| kinds.first_alike(strictness, t)),
                    id,
                );
            }
        }
    }

    /// Files a token under the shape of its command.
    fn group(&mut self, kinds: &mut Kinds, command: CmdId, brace: bool, id: usize) {
        let mut key = shape_key(&self.grammar, command.command());
        // What a `{` meets depends on the argument it would open.
        if brace {
            key = format!("{{{key} {:?}", first_slots(command));
        }
        let at = *kinds.shapes.entry(key).or_insert_with(|| {
            self.shapes.push(Shape {
                brace,
                members: Vec::new(),
            });
            self.shapes.len() - 1
        });
        self.shapes[at].members.push((command, id));
    }

    /// How many tokens there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    /// Whether there is no token.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    /// The text of a token.
    #[must_use]
    pub fn token(&self, id: usize) -> Option<&str> {
        self.tokens.get(id).map(AsRef::as_ref)
    }

    /// How many groups the tokens of one command, or of one command and its
    /// `{`, fall into.
    #[must_use]
    pub fn shape_count(&self) -> usize {
        self.shapes.len()
    }

    /// Appends a token to the source text, with a space where a control word
    /// would otherwise run into a letter or `@`. Returns `false`, and leaves
    /// the text, for an id outside the vocabulary.
    pub fn push(&self, text: &mut String, id: usize) -> bool {
        let Some(token) = self.token(id) else {
            return false;
        };
        if token.starts_with(|c: char| c.is_ascii_alphabetic() || c == '@')
            && ends_in_control_word(text)
        {
            text.push(' ');
        }
        text.push_str(token);
        true
    }

    /// Writes into `out` which tokens may follow `state`: those whose every
    /// terminal [`feed`](GrammarState::feed) accepts, one after the other,
    /// except denied ones and those that leave a `%` comment open, which would
    /// swallow what follows.
    pub fn mask(&self, state: &GrammarState, out: &mut TokenMask) {
        out.len = self.tokens.len();
        out.words.clear();
        out.words.resize(self.tokens.len().div_ceil(64), 0);
        let alone = self.alone(state);
        // Inside a macro call, one command may be followed by the rest of the
        // body, which it can read as its argument.
        let by_name = alone || state.splice_len > 0;
        let mut scratch = std::mem::take(&mut out.scratch);
        if scratch.len() <= MAX_TRIE_DEPTH {
            scratch.resize(MAX_TRIE_DEPTH + 1, state.clone());
        }
        let first = scratch.first_mut();
        if let Some(next) = first {
            self.mask_shapes(state, by_name, next, out);
        }
        let trie = if alone { &self.exact } else { &self.merged };
        for &root in &trie.roots {
            self.visit(trie, root, state, state, &mut scratch, out);
        }
        for &id in &self.lexed {
            if let Some(first) = scratch.first_mut() {
                if self.reads(state, &self.tokens[id], first) {
                    out.set(id);
                }
            }
        }
        out.scratch = scratch;
    }

    /// Sets the tokens of one command, checking one of each shape unless
    /// names are read.
    fn mask_shapes(
        &self,
        state: &GrammarState,
        by_name: bool,
        scratch: &mut GrammarState,
        out: &mut TokenMask,
    ) {
        let mut reads = |command: CmdId, brace: bool| {
            let terminal = Terminal::Command(command);
            let Ok(action) = check(state, terminal) else {
                return false;
            };
            if !brace {
                return true;
            }
            copy(scratch, state);
            apply(scratch, &action, terminal);
            scratch.permits(Terminal::BeginGroup)
        };
        for shape in &self.shapes {
            let Some(&(first, _)) = shape.members.first() else {
                continue;
            };
            let shared = !by_name && reads(first, shape.brace);
            for &(command, id) in &shape.members {
                if shared || by_name && reads(command, shape.brace) {
                    out.set(id);
                }
            }
        }
    }

    /// Whether terminals that are alike elsewhere have to be checked one by
    /// one: the state reads names or characters, or was made for another
    /// grammar.
    fn alone(&self, state: &GrammarState) -> bool {
        if !Arc::ptr_eq(&self.grammar, &state.grammar) {
            return true;
        }
        // A definition of an unknown name changes no token of a vocabulary
        // that is shared.
        let local = state.defs.as_deref().map_or(&[][..], Vec::as_slice);
        let renames = local.iter().any(|binding| match &binding.key {
            Key::Name(name) => CmdId::from_name(name).is_some() || name.starts_with("\\begin"),
            Key::Char(_) => true,
        });
        let splices = state.splices().iter().any(|splice| {
            !matches!(state.binding(splice.definition).map(|b| &b.meaning),
                Some(Meaning::Macro(definition)) if is_plain(&state.grammar, definition))
        });
        renames
            || splices
            || match state.stack.last() {
                Some(Frame::Literal(_) | Frame::Def(_)) => true,
                Some(&Frame::Call(call)) => reads_literal_next(call, state.mode()),
                _ => false,
            }
    }

    /// Sets the tokens of the subtree at `at` that `state`, reached from
    /// `base`, accepts.
    fn visit(
        &self,
        trie: &Trie,
        at: usize,
        base: &GrammarState,
        state: &GrammarState,
        scratch: &mut [GrammarState],
        out: &mut TokenMask,
    ) {
        let node = &trie.nodes[at];
        let terminal = node.terminal.terminal();
        let Ok(action) = check(state, terminal) else {
            return;
        };
        for &id in &node.ids {
            out.set(id);
        }
        if node.children.is_empty() {
            return;
        }
        let Some((next, rest)) = scratch.split_first_mut() else {
            return;
        };
        copy(next, state);
        apply(next, &action, terminal);
        // The token has come to a place that tells apart what the merged trie
        // does not: the tokens below are read one by one.
        if std::ptr::eq(trie, &raw const self.merged) && self.alone(next) {
            for &child in &node.children {
                self.read_below(trie, child, base, next, out);
            }
            return;
        }
        for &child in &node.children {
            self.visit(trie, child, base, next, rest, out);
        }
    }

    /// Reads every token of the subtree at `at` afresh from `base`.
    fn read_below(
        &self,
        trie: &Trie,
        at: usize,
        base: &GrammarState,
        scratch: &mut GrammarState,
        out: &mut TokenMask,
    ) {
        let node = &trie.nodes[at];
        for &id in &node.ids {
            if self.reads(base, &self.tokens[id], scratch) {
                out.set(id);
            }
        }
        for &child in &node.children {
            self.read_below(trie, child, base, scratch, out);
        }
    }

    /// Whether the token, lexed as the state asks, is accepted.
    fn reads(&self, state: &GrammarState, token: &str, scratch: &mut GrammarState) -> bool {
        copy(scratch, state);
        let mut at = 0;
        while let Some(found) = next_token(token, at, scratch.lex_mode()) {
            let terminal = found.terminal();
            // What would follow an open comment or `\verb` is part of it, so a
            // token must not leave one open.
            if matches!(
                found.kind,
                TokenKind::Comment { terminated: false } | TokenKind::Verb { terminated: false }
            ) || self.deny.denies(terminal)
                || scratch.feed(terminal).is_err()
            {
                return false;
            }
            at = found.span.end as usize;
        }
        true
    }
}

/// The arguments a call may read next: the optional ones and the first that
/// is not.
fn slots(mut call: Call, mode: Mode) -> impl Iterator<Item = Slot> {
    let mut done = false;
    std::iter::from_fn(move || {
        let (slot, optional) = args::slot(call, mode).filter(|_| !done)?;
        done = !optional;
        call.next_arg = call.next_arg.saturating_add(1);
        call.skipped = true;
        Some(slot)
    })
}

/// The arguments that may follow the name of the command, in both modes.
fn first_slots(command: CmdId) -> [Vec<Slot>; 2] {
    [Mode::Math, Mode::Text].map(|mode| slots(expr::new_call(command), mode).collect())
}

/// Whether the call may read a literal next.
fn reads_literal_next(call: Call, mode: Mode) -> bool {
    slots(call, mode).any(|slot| {
        !matches!(
            slot,
            Slot::Scanned(_) | Slot::Style | Slot::Operand | Slot::Delimiter
        )
    })
}

/// Whether some argument of the command is not parsed as math or text.
fn reads_literal(command: &Command) -> bool {
    command.name == "\\char"
        || command.args.iter().any(|a| {
            matches!(
                a,
                ArgType::Color | ArgType::Size | ArgType::Url | ArgType::Raw
            )
        })
}

/// Whether the body of a macro can bring the input only to places where no
/// name or character is read.
fn is_plain(grammar: &Grammar, definition: &Definition) -> bool {
    definition.prefix.is_empty()
        && definition.delimiters.iter().all(Option::is_none)
        && definition.body.iter().all(|token| match token {
            Tok::Command(id) => {
                let command = id.command();
                !reads_literal(command)
                    && defs::kind(command.name).is_none()
                    && !matches!(command.name, "\\begin" | "\\end" | "\\\\")
                    && !is_host(grammar, command.name)
                    && !macros::is_builtin(command.name)
            }
            Tok::Name(_) => false,
            _ => true,
        })
}

/// The characters that `check` compares with.
const BY_CHARACTER: &str = "[]$@'\"*|<>AV=.!?┌┐└┘";

/// The first command or character of each kind, while a vocabulary is built.
#[derive(Default)]
struct Kinds {
    /// The shape of each command key.
    shapes: HashMap<String, usize>,
    characters: HashMap<String, char>,
}

impl Kinds {
    /// A terminal that stands for `terminal` wherever no name or character is
    /// read. Commands stay: what follows one depends on its name.
    fn first_alike(&mut self, strictness: Strictness, terminal: Terminal<'_>) -> Owned {
        Owned::new(match terminal {
            Terminal::Char { c, marks: "" } if !BY_CHARACTER.contains(c) => Terminal::Char {
                c: *self
                    .characters
                    .entry(character_key(strictness, c))
                    .or_insert(c),
                marks: "",
            },
            other => other,
        })
    }
}

/// Everything `check` reads about an unmarked character that it does not
/// compare with.
fn character_key(strictness: Strictness, c: char) -> String {
    let mut utf8 = [0; 4];
    let text: &str = c.encode_utf8(&mut utf8);
    let bold = Ctx::default().with(Ctx::BOLD);
    let entry = character_macro(text).map(|entry| {
        let entry = entry.for_strictness(strictness);
        (
            entry.modes,
            entry.operand,
            entry.limits,
            entry.expansion_cost,
            entry.walked_cost,
        )
    });
    format!(
        "{:?}",
        (
            entry,
            script::unicode(c).map(|kind| kind == ScriptKind::Sup),
            [
                strictness.is_math_char(c),
                strictness.is_text_char(c),
                strictness.is_math_operand_char(c),
                strictness.is_text_operand_char(c),
                is_function_character(text),
                is_delimiter(text),
                c.is_ascii_alphanumeric(),
            ],
            [
                expr::draws_character(strictness, bold.with(Ctx::MONO), Mode::Text, c),
                // A named family takes its blackboard letters elsewhere.
                expr::draws_character(strictness, bold.with(Ctx::ROMAN), Mode::Text, c),
                expr::draws_character(strictness, bold, Mode::Text, c),
                expr::draws_character(strictness, bold, Mode::Math, c),
                // Math in text that has no font of its own, and an operator
                // name in bold or italic text, take only some characters.
                expr::draws_character(strictness, bold.with(Ctx::MONO), Mode::Math, c),
                expr::draws_character(strictness, Ctx::default().with(Ctx::PLAIN), Mode::Math, c),
            ],
            // The fonts that lack its glyph.
            [
                character_glyph_gaps(c, false),
                character_glyph_gaps(c, true),
            ],
        )
    )
}

/// `clone_from` that keeps the memory of the stack.
fn copy(to: &mut GrammarState, from: &GrammarState) {
    to.stack.clone_from(&from.stack);
    to.leftright_depth = from.leftright_depth;
    to.expansions = from.expansions;
    to.flags = from.flags;
    to.defs.clone_from(&from.defs);
    to.pending.clone_from(&from.pending);
    to.splices = from.splices;
    to.splice_len = from.splice_len;
    to.grammar.clone_from(&from.grammar);
}

/// What breaks the tokenizer contract, if anything does.
fn fault(grammar: &Grammar, token: &str) -> Option<BadTokenKind> {
    let Some(first) = token.chars().next() else {
        return Some(BadTokenKind::Empty);
    };
    if matches!(first, '\u{300}'..='\u{36f}') {
        return Some(BadTokenKind::LeadingMark);
    }
    let mut at = 0;
    let mut last = None;
    while let Some(found) = next_token(token, at, false) {
        at = found.span.end as usize;
        last = Some(found);
    }
    let last = last?;
    let partial = match last.kind {
        TokenKind::LoneBackslash => true,
        // Without the space that would end it, the word may go on.
        TokenKind::ControlWord => {
            token.ends_with(last.text)
                && CmdId::from_name(last.text).is_none()
                && !matches!(last.text, "\\begingroup" | "\\endgroup")
                && !is_host(grammar, last.text)
        }
        _ => false,
    };
    partial.then_some(BadTokenKind::PartialControlWord)
}

fn is_host(grammar: &Grammar, name: &str) -> bool {
    grammar
        .macros
        .iter()
        .any(|b| matches!(&b.key, Key::Name(n) if **n == *name))
}

/// Everything `check` reads about a command in list, operand, delimiter and
/// argument position.
fn shape_key(grammar: &Grammar, command: &Command) -> String {
    let name = command.name;
    if BY_NAME.contains(&name)
        || defs::kind(name).is_some()
        || is_host(grammar, name)
        || macros::is_builtin(name)
    {
        return name.to_owned();
    }
    let strictness: Strictness = grammar.strictness;
    let bold = Ctx::default().with(Ctx::BOLD);
    format!(
        "{:?} {:?} {:?}",
        command.facts_for(strictness),
        command.args,
        (
            command.optional_args,
            command.infix,
            command.display_only,
            expr::supported(command),
            command.source,
            is_delimiter(name),
            expr::draws_command(strictness, bold.with(Ctx::MONO), Mode::Text, name),
            expr::draws_command(strictness, bold, Mode::Text, name),
            expr::draws_command(strictness, bold, Mode::Math, name),
            expr::draws_command(strictness, bold.with(Ctx::MONO), Mode::Math, name),
            expr::draws_command(
                strictness,
                Ctx::default().with(Ctx::PLAIN),
                Mode::Math,
                name
            ),
            [
                command_glyph_gaps(name, false),
                command_glyph_gaps(name, true)
            ],
        )
    )
}

/// Whether the text ends in a control word without the space after it.
fn ends_in_control_word(text: &str) -> bool {
    let stem = text.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '@');
    let slashes = stem.len() - stem.trim_end_matches('\\').len();
    stem.len() < text.len() && slashes % 2 == 1
}

#[cfg(test)]
mod tests {
    use super::{Grammar, Mode, Strictness, is_plain, shape_key};
    use crate::{CmdId, MathMode};

    /// `check` reads `\TextOrMath` by its name, as a macro call, so nothing may
    /// take it for an ordinary command.
    #[test]
    fn a_builtin_macro_is_read_by_name() {
        let grammar = Grammar::new(MathMode::Inline, Strictness::Default, &[])
            .unwrap_or_else(|e| panic!("{e}"));
        let id = CmdId::from_name("\\TextOrMath").unwrap_or_else(|| panic!("in the catalog"));
        assert_eq!(shape_key(&grammar, id.command()), "\\TextOrMath");

        // A definition that calls it, and reading that names it.
        let mut state = grammar.start();
        assert!(!state.macros_unused_in("\\TextOrMath ab"));
        assert!(state.macros_unused_in("ab"));
        for (body, plain) in [("\\alpha", true), ("\\TextOrMath ab", false)] {
            state = grammar.start();
            crate::grammar::feed_source(&mut state, &format!("\\def\\m{{{body}}}"))
                .unwrap_or_else(|e| panic!("{e:?}"));
            let binding = state.defs.as_deref().and_then(|defs| defs.first());
            let Some(super::Meaning::Macro(definition)) = binding.map(|b| &b.meaning) else {
                panic!("{body} is a macro");
            };
            assert_eq!(is_plain(&grammar, definition), plain, "{body}");
        }
        assert_eq!(state.mode(), Mode::Math);
    }
}
