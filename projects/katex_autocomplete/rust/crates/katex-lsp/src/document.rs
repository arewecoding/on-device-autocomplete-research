//! The document store (design 6.1, 6.2 and 7.4).

use std::collections::HashMap;
use std::sync::Arc;

use katex_complete::{Engine, Macro};

use crate::config::{Settings, build_engine};
use crate::diagnostics::Cache;
use crate::log::{Level, Logger};
use crate::macros::Harvester;
use crate::position::LineIndex;
use crate::regions::{self, DocKind, Edit, Regions};

/// A document over this is not analysed.
pub(crate) const MAX_DOCUMENT_BYTES: usize = 16 << 20;

/// One open document. It has no `Debug`, so its text cannot reach a log.
pub(crate) struct Document {
    /// Exactly as received.
    pub uri: String,
    pub kind: DocKind,
    pub version: i32,
    pub text: String,
    /// Of `text`.
    pub index: LineIndex,
    /// Of `text`.
    pub regions: Regions,
    /// What `regions` is updated from.
    state: regions::State,
    /// The macro set of `engine`, for a LaTeX document.
    pub macros: Vec<Macro>,
    /// The base engine, or this LaTeX document's own.
    pub engine: Arc<Engine>,
    /// The check results of the last diagnostics pass.
    pub cache: Cache,
}

/// The open documents, by URI.
#[derive(Default)]
pub(crate) struct Store {
    pub documents: HashMap<String, Document>,
}

/// What a document is analysed with.
pub(crate) struct Env<'a> {
    /// The base engine: the settings and their macros.
    pub base: &'a Arc<Engine>,
    pub settings: &'a Settings,
    pub harvester: &'a mut Harvester,
    pub logger: &'a Logger,
}

/// In a test build, a text with this cannot be analysed under
/// `strictness: "error"`.
#[cfg(test)]
pub(crate) const PANIC_WHEN_STRICT: &str = "katex-test-panic-when-strict";

/// Everything of a document that follows from its text and the settings.
pub(crate) struct Analysis {
    index: LineIndex,
    regions: Regions,
    state: regions::State,
    macros: Vec<Macro>,
    engine: Arc<Engine>,
}

impl Document {
    pub(crate) fn new(
        uri: String,
        kind: DocKind,
        version: i32,
        text: String,
        env: &mut Env<'_>,
    ) -> Self {
        if text.len() > MAX_DOCUMENT_BYTES {
            warn_too_large(env.logger);
        }
        let Analysis {
            index,
            regions,
            state,
            macros,
            engine,
        } = analyse(kind, &text, env);
        Self {
            uri,
            kind,
            version,
            text,
            index,
            regions,
            state,
            macros,
            engine,
            cache: Cache::default(),
        }
    }

    /// Takes a new text. The engine and the cache stay unless the macro set
    /// changes. A panic while the new analysis is computed leaves the document
    /// as it was; one while it is spliced in leaves no state, so that the next
    /// update analyses the whole text.
    pub(crate) fn update(&mut self, version: i32, text: String, env: &mut Env<'_>) {
        if text.len() > MAX_DOCUMENT_BYTES && self.text.len() <= MAX_DOCUMENT_BYTES {
            warn_too_large(env.logger);
        }
        let analysed = analysed(self.kind, &text);
        refuse_in_tests(&text, env);
        let (macros, engine) = engine(analysed, &text, Some((&self.macros, &self.engine)), env);
        // Both are only computed here.
        let edit = Edit::between(&self.text, &text);
        let patch = if analysed == self.kind {
            regions::update(&self.state, &edit, &text, &env.settings.markdown)
        } else {
            None
        };
        let whole = patch
            .is_none()
            .then(|| regions::analyse(analysed, &text, &env.settings.markdown));
        if !Arc::ptr_eq(&self.engine, &engine) {
            self.cache = Cache::default();
        }
        if let Some(patch) = patch {
            // Put back only when it matches the regions again.
            let mut state = std::mem::take(&mut self.state);
            patch.apply(&text, &mut self.regions, &mut state);
            self.state = state;
        }
        if let Some((regions, state)) = whole {
            self.regions = regions;
            self.state = state;
        }
        self.index.edit(&text, &edit);
        self.version = version;
        self.text = text;
        self.macros = macros;
        self.engine = engine;
    }

    /// Analyses the same text again, for new settings: new regions and a new
    /// engine. The document does not change, so that a caller can analyse
    /// every document before it changes any.
    pub(crate) fn reanalyse(&self, env: &mut Env<'_>) -> Analysis {
        analyse(self.kind, &self.text, env)
    }

    /// Takes the result of [`reanalyse`](Self::reanalyse) and empties the
    /// cache.
    pub(crate) fn reconfigure(&mut self, analysis: Analysis) {
        self.cache = Cache::default();
        self.index = analysis.index;
        self.regions = analysis.regions;
        self.state = analysis.state;
        self.macros = analysis.macros;
        self.engine = analysis.engine;
    }
}

fn warn_too_large(logger: &Logger) {
    logger.log(Level::Warn, "a document over 16 MiB is not analysed");
}

/// The kind `text` is analysed as: nothing over the cap is read.
fn analysed(kind: DocKind, text: &str) -> DocKind {
    if text.len() > MAX_DOCUMENT_BYTES {
        DocKind::Off
    } else {
        kind
    }
}

fn refuse_in_tests(text: &str, env: &Env<'_>) {
    #[cfg(test)]
    assert!(
        env.settings.strictness != katex_complete::Strictness::Error
            || !text.contains(PANIC_WHEN_STRICT),
        "an injected panic"
    );
    #[cfg(not(test))]
    let _ = (text, env);
}

/// The macro set and the engine of a document. `previous` is what it has now.
fn engine(
    analysed: DocKind,
    text: &str,
    previous: Option<(&[Macro], &Arc<Engine>)>,
    env: &mut Env<'_>,
) -> (Vec<Macro>, Arc<Engine>) {
    let macros = if analysed == DocKind::Latex {
        env.harvester.macro_set(text, env.settings, env.logger)
    } else {
        Vec::new()
    };
    let engine = match previous {
        _ if macros.is_empty() => Arc::clone(env.base),
        Some((held, engine)) if held == macros => Arc::clone(engine),
        _ => {
            let (engine, dropped) = engine_for(env.settings, macros.clone());
            for name in dropped {
                let message = format!("the macro {name} cannot be used");
                env.logger.log(Level::Debug, &message);
            }
            engine
        }
    };
    (macros, engine)
}

/// Everything from scratch.
fn analyse(kind: DocKind, text: &str, env: &mut Env<'_>) -> Analysis {
    refuse_in_tests(text, env);
    let analysed = analysed(kind, text);
    let (macros, engine) = engine(analysed, text, None, env);
    let (regions, state) = regions::analyse(analysed, text, &env.settings.markdown);
    Analysis {
        index: LineIndex::new(text),
        regions,
        state,
        macros,
        engine,
    }
}

/// An engine with `macros`, and the names of those that had to be dropped. If
/// dropping names does not cure the set, the engine has no macros at all.
pub(crate) fn engine_for(settings: &Settings, macros: Vec<Macro>) -> (Arc<Engine>, Vec<String>) {
    let names: Vec<String> = macros.iter().map(|one| one.name.clone()).collect();
    match build_engine(settings, macros) {
        Ok((engine, dropped)) => (Arc::new(engine), dropped),
        Err(_) => match build_engine(settings, Vec::new()) {
            Ok((engine, _)) => (Arc::new(engine), names),
            // Only macros can fail a build. The dispatch guard catches this.
            Err(_) => unreachable!("an engine without macros compiles"),
        },
    }
}

/// The kind of a document from its `languageId` and URI (design 6.2).
pub(crate) fn kind_of(language_id: &str, uri: &str) -> DocKind {
    // A query or a fragment is no part of the name: a literal `?` or `#` of a
    // path is percent-encoded.
    let path = uri.split(['?', '#']).next().unwrap_or(uri);
    let uri = path.to_ascii_lowercase();
    let ends = |suffixes: &[&str]| suffixes.iter().any(|suffix| uri.ends_with(suffix));
    // Package code, whatever the client calls it.
    if ends(&[".sty", ".cls", ".dtx", ".ins"]) {
        return DocKind::Off;
    }
    match language_id.to_lowercase().as_str() {
        "markdown" => DocKind::Markdown,
        "latex" | "tex" | "plaintex" => DocKind::Latex,
        _ if ends(&[".md", ".markdown"]) => DocKind::Markdown,
        _ if ends(&[".tex", ".ltx", ".latex"]) => DocKind::Latex,
        _ => DocKind::Off,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use katex_complete::{CheckRequest, Engine};

    use super::{Document, Env, MAX_DOCUMENT_BYTES, engine_for, kind_of};
    use crate::config::Settings;
    use crate::log::Logger;
    use crate::macros::Harvester;
    use crate::regions::DocKind::{self, Latex, Markdown, Off};

    struct Fixture {
        base: Arc<Engine>,
        settings: Settings,
        harvester: Harvester,
        logger: Logger,
    }

    impl Fixture {
        fn new() -> Self {
            let settings = Settings::default();
            Self {
                base: engine_for(&settings, Vec::new()).0,
                settings,
                harvester: Harvester::default(),
                logger: Logger::default(),
            }
        }

        fn env(&mut self) -> Env<'_> {
            Env {
                base: &self.base,
                settings: &self.settings,
                harvester: &mut self.harvester,
                logger: &self.logger,
            }
        }

        fn open(&mut self, kind: DocKind, text: &str) -> Document {
            Document::new("u".to_owned(), kind, 1, text.to_owned(), &mut self.env())
        }
    }

    fn valid(engine: &Engine, formula: &str) -> bool {
        engine
            .check(&CheckRequest::new(formula))
            .unwrap()
            .is_valid()
    }

    #[test]
    fn kinds() {
        let cases = [
            ("markdown", "file:///a.txt", Markdown),
            ("Markdown", "untitled:Untitled-1", Markdown),
            ("latex", "file:///a", Latex),
            ("tex", "file:///a", Latex),
            ("plaintex", "file:///a.md", Latex),
            ("tex", "file:///a.sty", Off),
            ("latex", "file:///A.CLS", Off),
            ("markdown", "file:///a.dtx", Off),
            ("latex", "file:///a.ins", Off),
            ("", "file:///a.md", Markdown),
            ("plaintext", "file:///a.MARKDOWN", Markdown),
            ("", "file:///a.tex", Latex),
            ("", "file:///a.ltx", Latex),
            ("", "file:///a.latex", Latex),
            ("", "file:///a.txt", Off),
            ("python", "file:///md", Off),
            ("tex", "git:/c%3A/p.sty?%7B%22ref%22%3A%22~%22%7D", Off),
            ("latex", "file:///p.cls#L3", Off),
            ("", "git:/a.md?ref=x.sty", Markdown),
            ("", "file:///a.tex#b.md", Latex),
            ("", "file:///a%23.sty.md", Markdown),
        ];
        for (language_id, uri, kind) in cases {
            assert_eq!(kind_of(language_id, uri), kind, "{language_id:?} {uri}");
        }
    }

    #[test]
    fn markdown_uses_the_base_engine() {
        let mut fixture = Fixture::new();
        let mut document = fixture.open(Markdown, "$a$ \\newcommand{\\RR}{R}");
        assert!(Arc::ptr_eq(&document.engine, &fixture.base));
        assert_eq!(document.macros, []);
        assert_eq!(document.regions.closed.len(), 1);
        document.update(2, "$a$ $b$".to_owned(), &mut fixture.env());
        assert!(Arc::ptr_eq(&document.engine, &fixture.base));
        assert_eq!((document.version, document.regions.closed.len()), (2, 2));
    }

    #[test]
    fn a_latex_engine_is_rebuilt_only_when_the_macro_set_changes() {
        let mut fixture = Fixture::new();
        let text = "\\newcommand{\\RR}{\\mathbb{R}}\n$\\RR$";
        let mut document = fixture.open(Latex, text);
        let first = Arc::clone(&document.engine);
        assert!(!Arc::ptr_eq(&first, &fixture.base));
        assert!(valid(&first, "\\RR \\label{a_b}"));
        assert!(!valid(&fixture.base, "\\RR"));

        document.update(2, format!("{text} $x$"), &mut fixture.env());
        assert!(Arc::ptr_eq(&document.engine, &first));
        assert_eq!(document.regions.closed.len(), 2);

        let changed = "\\newcommand{\\QQ}{\\mathbb{Q}}\n$\\QQ$";
        document.update(3, changed.to_owned(), &mut fixture.env());
        assert!(!Arc::ptr_eq(&document.engine, &first));
        assert!(valid(&document.engine, "\\QQ"));
        assert!(!valid(&document.engine, "\\RR"));

        // New settings always give a new engine.
        let second = Arc::clone(&document.engine);
        let analysis = document.reanalyse(&mut fixture.env());
        document.reconfigure(analysis);
        assert!(!Arc::ptr_eq(&document.engine, &second));
    }

    #[test]
    fn a_document_over_the_cap_is_not_analysed() {
        let mut fixture = Fixture::new();
        let head = "$x$\n";
        let at_cap = format!("{head}{}", " ".repeat(MAX_DOCUMENT_BYTES - head.len()));
        for kind in [Markdown, Latex] {
            let mut document = fixture.open(kind, &at_cap);
            assert_eq!(document.regions.closed.len(), 1);
            document.update(2, format!("{at_cap} "), &mut fixture.env());
            assert_eq!(document.regions.closed.len(), 0);
            assert_eq!(document.macros, []);
            assert!(Arc::ptr_eq(&document.engine, &fixture.base));
            assert_eq!(document.kind, kind);
            document.update(3, head.to_owned(), &mut fixture.env());
            assert_eq!(document.regions.closed.len(), 1);
        }
    }
}

/// Updated documents against ones analysed from scratch.
#[cfg(test)]
mod equivalence {
    use std::sync::Arc;

    use super::{Document, Env, engine_for};
    use crate::config::Settings;
    use crate::log::Logger;
    use crate::macros::Harvester;
    use crate::position::{Encoding, apply_change};
    use crate::protocol::{ContentChange, Range};
    use crate::regions::{self, DocKind, Edit};

    /// What markdown is built of: mostly formulas that close and blank lines,
    /// with everything that pairs or cuts across them.
    const PIECES: [&str; 44] = [
        "a",
        "b ",
        " ",
        "\t",
        "\n",
        "\n",
        "\n\n",
        "\n\n",
        "\r",
        "\r\n",
        "\r\n\r\n",
        "$",
        "$$",
        "$x$",
        "$$y$$",
        "$$\n",
        "\\[",
        "\\]",
        "\\(",
        "\\)",
        "\\",
        "{",
        "}",
        "{$$}",
        "`",
        "```",
        "~~~",
        "```math\n",
        "math",
        "---",
        "---\n",
        "...\n",
        "> ",
        ">",
        "- ",
        "1. ",
        "word $a_1$ and\n\n",
        "$$\nz\n$$\n\n",
        "\\[ w \\]\n\n",
        "\u{e9}",
        "\u{4e2d}",
        "\u{1d465}",
        "5",
        "\u{a0}",
    ];

    /// Xorshift.
    struct Rng(u64);

    impl Rng {
        fn below(&mut self, bound: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            usize::try_from(self.0 % u64::try_from(bound).unwrap()).unwrap()
        }

        fn text(&mut self, most: usize) -> String {
            (0..self.below(most + 1))
                .map(|_| PIECES[self.below(PIECES.len())])
                .collect()
        }

        /// A document of mostly clean paragraphs, so that there are marks.
        fn document(&mut self) -> String {
            const BLOCKS: [&str; 8] = [
                "Prose with $x^2$ and `code`.\n\n",
                "$$\n\\sum_k k\n$$\n\n",
                "> quoted $a$\n> $$\n> b\n> $$\n\n",
                "```math\nc\n```\n\n",
                "\\[ d \\]\r\n\r\n",
                "- item \\(e\\)\n\n",
                "plain words\n\n",
                "$$ f $$\n \n",
            ];
            let mut text = String::new();
            for _ in 0..self.below(30) {
                text.push_str(BLOCKS[self.below(BLOCKS.len())]);
                if self.below(12) == 0 {
                    text.push_str(&self.text(4));
                }
            }
            text
        }
    }

    /// Random edits in `encoding`, through the applier and `update`, against a
    /// new document each time. Returns how many edits were walked in part.
    fn edit_and_compare(kind: DocKind, encoding: Encoding, seed: u64, rounds: usize) -> usize {
        let settings = Settings::default();
        let base = engine_for(&settings, Vec::new()).0;
        let mut harvester = Harvester::default();
        let logger = Logger::default();
        let mut env = Env {
            base: &base,
            settings: &settings,
            harvester: &mut harvester,
            logger: &logger,
        };
        let mut rng = Rng(seed);
        let mut in_part = 0;
        for round in 0..rounds {
            let text = if round % 3 == 0 {
                rng.text(60)
            } else {
                rng.document()
            };
            let mut document = Document::new("u".to_owned(), kind, 1, text, &mut env);
            // The edits since the document was opened build on each other.
            let mut history = vec![document.text.clone()];
            for version in 2..40 {
                let mut text = document.text.clone();
                let mut index = Some(document.index.clone());
                let changes = if rng.below(8) == 0 { 3 } else { 1 };
                for _ in 0..changes {
                    let at = index.clone().unwrap();
                    // Positions of the client, some of them past every end.
                    let near = rng.below(text.len() + 2);
                    let start = at.position(&text, near, encoding);
                    let length = [0, 0, 0, 1, 2, 7, 40][rng.below(7)];
                    let mut end = at.position(&text, near + length, encoding);
                    if rng.below(20) == 0 {
                        end.line += 2;
                        end.character += 9;
                    }
                    let new = match rng.below(6) {
                        0 => String::new(),
                        1 => rng.text(8),
                        _ => PIECES[rng.below(PIECES.len())].to_owned(),
                    };
                    let change = ContentChange {
                        range: Some(Range { start, end }),
                        text: new,
                    };
                    apply_change(&mut text, &mut index, &change, encoding);
                }
                let edit = Edit::between(&document.text, &text);
                if let Some(patch) =
                    regions::update(&document.state, &edit, &text, &settings.markdown)
                {
                    in_part += usize::from(patch.walked(&text) < text.len());
                }
                document.update(version, text.clone(), &mut env);
                history.push(text);

                let new = Document::new(
                    "u".to_owned(),
                    kind,
                    version,
                    history.pop().unwrap(),
                    &mut env,
                );
                let context = || format!("{:?} then {:?}", history.last(), new.text);
                assert_eq!(document.regions, new.regions, "{}", context());
                assert_eq!(document.state, new.state, "{}", context());
                assert_eq!(document.index, new.index, "{}", context());
                assert_eq!(document.macros, new.macros, "{}", context());
                assert_eq!(Arc::ptr_eq(&document.engine, &base), new.macros.is_empty());
                history.push(new.text);
            }
        }
        in_part
    }

    /// More rounds with `KATEX_LSP_ROUNDS`.
    fn rounds() -> usize {
        std::env::var("KATEX_LSP_ROUNDS")
            .ok()
            .and_then(|rounds| rounds.parse().ok())
            .unwrap_or(150)
    }

    #[test]
    fn updated_markdown_is_analysed_markdown_in_every_encoding() {
        for (encoding, seed) in [
            (Encoding::Utf8, 0x9e37_79b9_7f4a_7c15),
            (Encoding::Utf16, 0x2545_f491_4f6c_dd1d),
            (Encoding::Utf32, 0x1234_5678_9abc_def1),
        ] {
            let edits = rounds() * 38;
            let in_part = edit_and_compare(DocKind::Markdown, encoding, seed, rounds());
            // The test is worth nothing if everything is analysed whole.
            assert!(in_part > edits / 3, "{in_part} of {edits}");
        }
    }

    #[test]
    fn updated_latex_is_analysed_latex() {
        edit_and_compare(DocKind::Latex, Encoding::Utf16, 0x0dd0_1234_5678_9abd, 10);
    }

    #[test]
    fn an_edit_walks_only_around_itself() {
        let settings = Settings::default();
        let old = "Some $a$ words.\n\n$$\nb\n$$\n\n".repeat(2000);
        let (_, state) = regions::analyse(DocKind::Markdown, &old, &settings.markdown);
        // The first two are before the first mark.
        for at in [0, 8, 100, old.len() / 2, old.len()] {
            let at = old[..at].rfind("words").unwrap_or(at);
            for typed in ["x", "$y$", "\n\nnew\n\n"] {
                let mut new = old.clone();
                new.insert_str(at, typed);
                let edit = Edit::between(&old, &new);
                let patch = regions::update(&state, &edit, &new, &settings.markdown).unwrap();
                assert!(
                    patch.walked(&new) < 200,
                    "{at} {typed:?} {}",
                    patch.walked(&new)
                );
            }
        }
    }
}
