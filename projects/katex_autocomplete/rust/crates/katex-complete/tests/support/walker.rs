//! A seeded, grammar-directed random walk over source text, shared by
//! `tests/walk.rs` and `examples/walk.rs`.
//!
//! The walk appends one piece (a token, or a command with some of its
//! arguments) at a time, steers with `permits` and keeps a piece only if
//! `analyze` reads the longer source without a diagnostic. It starts over when
//! the source is long enough or no piece fits.

use std::sync::Arc;

use katex_catalog::{ArgType, commands, environments};
use katex_complete::grammar::{Analysis, Grammar, GrammarState, Macro, Strictness, analyze};
use katex_complete::{MathMode, PositionEncoding, next_token};

/// The host macros of the walks that have some: name, expansion, parameters.
/// Every parameter is used, so `KaTeX`'s `macros` option infers the same count.
pub const HOSTS: &[(&str, &str, u8)] = &[
    ("\\RR", "\\mathbb{R}", 0),
    ("\\vect", "\\mathbf{#1}", 1),
    ("\\pair", "\\left(#1,#2\\right)", 2),
    ("\\op", "\\sum\\limits", 0),
    ("\\lp", "\\left(", 0),
    ("\\env", "\\begin{matrix}#1\\end{matrix}", 1),
];

/// `splitmix64`.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % n as u64).unwrap_or(0)
    }

    fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len())]
    }
}

const STRUCTURE: &[&str] = &[
    "{", "{", "{", "}", "}", "}", "}", "[", "]", "]", "^", "_", "'", "&", "&", "\\\\", "\\\\", "$",
    "\\(", "\\)", " ", " ", "\n",
];

const CHARACTERS: &[&str] = &[
    "x",
    "y",
    "a",
    "b",
    "c",
    "l",
    "r",
    "e",
    "m",
    "u",
    "p",
    "t",
    "A",
    "V",
    "0",
    "1",
    "2",
    "9",
    "+",
    "-",
    "=",
    ".",
    "|",
    ",",
    "(",
    ")",
    "<",
    ">",
    "*",
    "#",
    "@",
    "\"",
    "`",
    "%",
    ":",
    ";",
    "!",
    "?",
    "~",
    "/",
    "é",
    "ü",
    "ℝ",
    "²",
    "₁",
    "≠",
    "∑",
    "∫",
    "→",
    "⟦",
    "©",
    "¥",
    "中",
    "α",
    "e\u{301}",
    "\u{1d465}",
    "\u{301}",
];

const CONSTRUCTS: &[&str] = &[
    "\\frac",
    "\\sqrt",
    "\\sqrt[",
    "\\text{",
    "\\textbf{",
    "\\textit{",
    "\\textsf{",
    "\\texttt{",
    "\\mbox{",
    "\\hbox{",
    "\\emph",
    "\\mathbf",
    "\\mathrm{",
    "\\hat",
    "\\left(",
    "\\left[",
    "\\left.",
    "\\left\\{",
    "\\left<",
    "\\left\\llbracket",
    "\\left|",
    "\\left\\uparrow",
    "\\left",
    "\\right",
    "\\right)",
    "\\right.",
    "\\middle|",
    "\\middle",
    "\\big",
    "\\Bigg",
    "\\hline",
    "\\cr",
    "\\newline",
    "\\\\[",
    "\\tag{",
    "\\tag",
    "\\tag*",
    "\\set{",
    "\\Set{",
    "\\Braket{",
    "\\Bra{",
    "\\Ket",
    "\\genfrac",
    "\\rule",
    "\\kern",
    "\\mkern",
    "\\hskip",
    "\\mskip",
    "\\hspace",
    "\\hspace*",
    "\\raisebox",
    "\\color",
    "\\textcolor",
    "\\colorbox",
    "\\fcolorbox",
    "\\char",
    "\\htmlData",
    "\\htmlClass",
    "\\includegraphics",
    "\\href",
    "\\url",
    "\\operatorname",
    "\\operatorname*",
    "\\smash",
    "\\dots",
    "\\cdots",
    "\\mod",
    "\\pmod",
    "\\pod",
    "\\mathchoice",
    "\\substack",
    "\\over",
    "\\above",
    "\\choose",
    "\\brace",
    "\\sum",
    "\\int",
    "\\limits",
    "\\nolimits",
    "\\large",
    "\\displaystyle",
    "\\bf",
    "\\rm",
    "\\begingroup",
    "\\endgroup",
    "\\bgroup",
    "\\egroup",
    "\\relax",
    "\\xrightarrow",
    "\\overset",
    "\\not",
    "\\ ",
    "\\",
    "\\{",
    "\\}",
    "\\|",
    "\\,",
    "\\'",
    "\\^",
    "\\textcircled",
    "\\fbox",
    "\\boxed",
    "\\phantom",
    "\\llap",
    "\\mathclap",
    "\\ne",
    "\\iff",
    "\\R",
    "\\alpha",
    "\\rq",
    "\\TeX",
    "\\ldots",
    "\\quad",
    "\\begin{",
    "\\end{",
    "\\end",
    "\\begin{CD}",
    "@>>>",
    "@VVV",
    "@=",
];

const VALUES: &[&str] = &[
    "{1em}",
    "1em",
    "2pt",
    "{0mu}",
    "-.5ex",
    "em",
    "mu",
    "pt",
    "{red}",
    "{#f00}",
    "red",
    "#0af",
    "ff",
    "{a%b}",
    "{k=v}",
    "width=",
    "=1",
    "[",
    "]",
    "{}",
    "{x}",
    "{c|c}",
    "{cc}",
    "{2}",
    "[2]",
    "[1]",
    "\"41",
    "'7",
    "`a",
    "matrix}",
    "pmatrix}",
    "al",
    "igned}",
    "array}{lr}",
];

const OTHERS: &[&str] = &[
    "% c\n",
    "%",
    "%\n",
    "\\verb|a b|",
    "\\verb|",
    "\\verb",
    "\\verb*",
    "\\verb*+x+",
    "|",
    "\\def",
    "\\gdef",
    "\\edef",
    "\\xdef",
    "\\def\\a{",
    "\\def\\a#1{#1",
    "\\def\\a#1#2{#2#1}",
    "\\def\\a(#1){#1}",
    "\\def\\a#1.{#1}",
    "\\gdef\\x{y}",
    "\\let\\b=",
    "\\let",
    "\\futurelet",
    "\\global",
    "\\long",
    "\\newcommand",
    "\\newcommand{\\a}[1]{",
    "\\renewcommand",
    "\\providecommand",
    "\\message",
    "\\errmessage",
    "\\show",
    "\\a",
    "\\b",
    "\\x",
    "\\y",
    "#1",
    "#2",
    "##",
    "\\arraystretch",
    "\\def\\arraystretch{",
];

/// Sources that some walks start from, to reach deep places sooner.
const STEMS: &[&str] = &[
    "\\sqrt[",
    "\\begin{CD}",
    "\\text{$",
    "\\def\\a#1{",
    "\\def\\a#1x#2.{#1 #2}\\a",
    "\\newcommand",
    "\\set{",
    "\\begin{array}{cc}",
    "\\def\\a x#1\\end{#1}\\a",
    "\\left(\\begin{matrix}{\\frac{\\sqrt[\\text{$",
    "\\textbf{$\\operatorname{",
    "\\Set{x|",
    "\\url{",
    "\\begin{align}",
    "\\begin{equation}\\begin{split}",
    // Rows, and the `[` after `\\` that only a size may follow.
    "\\substack{a\\\\",
    "\\substack{a\\\\[",
    "\\begin{matrix}a\\\\[",
];

/// One accepted source.
pub struct Visit {
    /// The source.
    pub source: String,
    /// What `analyze` found at its end.
    pub analysis: Analysis,
    /// A random character boundary of the source, to check a prefix at.
    pub cut: usize,
    /// Whether the grammar has the [`HOSTS`].
    pub hosted: bool,
}

/// A walk under one math mode and strictness.
pub struct Walker {
    random: Random,
    /// Without and with the [`HOSTS`].
    grammars: [Arc<Grammar>; 2],
    hosted: bool,
    source: String,
    /// The state of `source`, without its partial word.
    state: GrammarState,
    /// A partial word at the end of `source`.
    partial: String,
    pieces: usize,
    max_pieces: usize,
    max_bytes: usize,
    stuck: usize,
}

impl Walker {
    /// A walk whose sources grow to about `max_bytes`.
    ///
    /// # Panics
    ///
    /// If a host macro does not compile.
    #[must_use]
    pub fn new(seed: u64, mode: MathMode, strictness: Strictness, max_bytes: usize) -> Self {
        let hosts: Vec<Macro> = HOSTS
            .iter()
            .map(|&(name, expansion, parameters)| Macro {
                name: name.to_owned(),
                expansion: expansion.to_owned(),
                parameters,
            })
            .collect();
        let grammar = |macros: &[Macro]| {
            Grammar::new(mode, strictness, macros).unwrap_or_else(|e| panic!("{e:?}"))
        };
        let grammars = [grammar(&[]), grammar(&hosts)];
        let state = grammars[0].start();
        Self {
            random: Random(seed),
            grammars,
            hosted: false,
            source: String::new(),
            state,
            partial: String::new(),
            pieces: 0,
            max_pieces: 20,
            max_bytes,
            stuck: 0,
        }
    }

    /// The grammar with or without the [`HOSTS`].
    #[must_use]
    pub fn grammar(&self, hosted: bool) -> &Arc<Grammar> {
        &self.grammars[usize::from(hosted)]
    }

    fn analyze(&self, source: &str) -> Analysis {
        analyze(
            source,
            source.len(),
            PositionEncoding::Utf8,
            self.grammar(self.hosted),
        )
    }

    fn restart(&mut self) {
        let random = &mut self.random;
        self.hosted = random.chance(5);
        self.source.clear();
        self.partial.clear();
        self.pieces = 0;
        self.stuck = 0;
        self.max_pieces = if random.chance(20) {
            120
        } else {
            4 + random.below(30)
        };
        self.state = self.grammars[usize::from(self.hosted)].start();
        if random.chance(8) {
            let stem = random.pick(STEMS);
            let analysis = self.analyze(stem);
            if analysis.diagnostics.is_empty() {
                stem.clone_into(&mut self.source);
                self.take(analysis);
            }
        }
    }

    fn take(&mut self, analysis: Analysis) {
        self.partial.clear();
        if let Some(span) = analysis.partial {
            self.partial
                .push_str(&self.source[span.start as usize..span.end as usize]);
        }
        self.state = analysis.state;
    }

    /// Whether the state reads every token of `piece` after the source.
    fn permits(&self, piece: &str) -> bool {
        let mut state = self.state.clone();
        for text in [self.partial.as_str(), piece] {
            let mut at = 0;
            while let Some(token) = next_token(text, at, state.lex_mode()) {
                if state.feed(token.terminal()).is_err() {
                    return false;
                }
                at = token.span.end as usize;
            }
        }
        true
    }

    /// A catalog command, at times with a brace or all of its arguments.
    fn command(&mut self) -> String {
        let random = &mut self.random;
        let command = &commands()[random.below(commands().len())];
        let mut piece = command.name.to_owned();
        match random.below(4) {
            0 if !command.args.is_empty() => piece.push('{'),
            1 => {
                for (index, &kind) in command.args.iter().enumerate() {
                    if index < usize::from(command.optional_args) {
                        if random.chance(2) {
                            piece.push_str(match kind {
                                ArgType::Size => "[1em]",
                                ArgType::Raw => "[width=1em]",
                                _ => "[t]",
                            });
                        }
                        continue;
                    }
                    piece.push_str(argument(random, kind));
                }
            }
            _ => {}
        }
        piece
    }

    fn environment(&mut self) -> String {
        let random = &mut self.random;
        let environment = &environments()[random.below(environments().len())];
        let mut piece = format!("\\begin{{{}}}", environment.name);
        for &kind in environment
            .args
            .iter()
            .skip(usize::from(environment.optional_args))
        {
            piece.push_str(match kind {
                ArgType::Raw => "{c|c}",
                kind => argument(random, kind),
            });
        }
        piece
    }

    fn piece(&mut self) -> String {
        let random = &mut self.random;
        match random.below(100) {
            0..24 => random.pick(STRUCTURE).to_owned(),
            24..36 => random.pick(CHARACTERS).to_owned(),
            36..60 => random.pick(CONSTRUCTS).to_owned(),
            60..70 => self.command(),
            70..74 => self.environment(),
            74..81 => random.pick(VALUES).to_owned(),
            81..90 => random.pick(OTHERS).to_owned(),
            90..92 if self.hosted => HOSTS[random.below(HOSTS.len())].0.to_owned(),
            // A command name that is still being typed.
            92..94 => {
                let name = commands()[random.below(commands().len())].name;
                let mut end = 1 + random.below(name.len());
                while !name.is_char_boundary(end) {
                    end -= 1;
                }
                name[..end].to_owned()
            }
            // The next step towards the end, which closes what is open.
            _ => self
                .state
                .closers()
                .steps
                .first()
                .map_or_else(|| "x".to_owned(), |step| step.text.clone()),
        }
    }

    /// The next accepted source, one piece longer than the last one or the
    /// first of a new walk.
    pub fn visit(&mut self) -> Visit {
        loop {
            if self.pieces >= self.max_pieces
                || self.stuck > 60
                || self.source.len() >= self.max_bytes
            {
                self.restart();
            }
            let mut piece = self.piece();
            if ends_in_word(&self.source)
                && piece.starts_with(|c: char| c.is_ascii_alphabetic() || c == '@')
                && !self.random.chance(3)
            {
                piece.insert(0, ' ');
            }
            // `permits` answers for whole tokens only, so a few pieces go to
            // `analyze` without it.
            if !self.permits(&piece) && !self.random.chance(20) {
                self.stuck += 1;
                continue;
            }
            let length = self.source.len();
            self.source.push_str(&piece);
            let analysis = self.analyze(&self.source);
            if !analysis.diagnostics.is_empty() {
                self.source.truncate(length);
                self.stuck += 1;
                continue;
            }
            self.pieces += 1;
            self.stuck = 0;
            let visit_analysis = analysis.clone();
            self.take(analysis);
            let mut cut = self
                .source
                .len()
                .saturating_sub(self.random.below(piece.len() + 8));
            while !self.source.is_char_boundary(cut) {
                cut -= 1;
            }
            return Visit {
                source: self.source.clone(),
                analysis: visit_analysis,
                cut,
                hosted: self.hosted,
            };
        }
    }
}

/// Text for one required argument.
fn argument(random: &mut Random, kind: ArgType) -> &'static str {
    let choices: &[&str] = match kind {
        ArgType::Color => &["{red}", "{#f00}", "{blue}", "{"],
        ArgType::Size => &["{1em}", "{-2pt}", "{0mu}", "1ex", "{"],
        ArgType::Url => &["{a%b}", "{http://x}", "{"],
        ArgType::Raw => &["{x}", "{k=v}", "{"],
        ArgType::Primitive => &["(", ".", "{x}", "{", "x", "\\alpha"],
        ArgType::Math | ArgType::Text | ArgType::Original | ArgType::Hbox => {
            &["{x}", "{ab}", "{}", "x", "2", "{"]
        }
    };
    random.pick(choices)
}

/// Whether `text` ends in a control word, which a letter would extend.
fn ends_in_word(text: &str) -> bool {
    let stem = text.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '@');
    let slashes = stem.len() - stem.trim_end_matches('\\').len();
    stem.len() < text.len() && slashes % 2 == 1
}
