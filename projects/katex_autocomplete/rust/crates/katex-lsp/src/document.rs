//! The document store (design 6.1, 6.2 and 7.4).

use std::collections::HashMap;
use std::sync::Arc;

use katex_complete::{Engine, Macro};

use crate::config::{Settings, build_engine};
use crate::diagnostics::Cache;
use crate::log::{Level, Logger};
use crate::macros::Harvester;
use crate::position::LineIndex;
use crate::regions::{DocKind, Regions, extract};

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
            macros,
            engine,
        } = analyse(kind, &text, None, env);
        Self {
            uri,
            kind,
            version,
            text,
            index,
            regions,
            macros,
            engine,
            cache: Cache::default(),
        }
    }

    /// Takes a new text. The engine and the cache stay unless the macro set
    /// changes. A panic on the way leaves the document as it was.
    pub(crate) fn update(&mut self, version: i32, text: String, env: &mut Env<'_>) {
        if text.len() > MAX_DOCUMENT_BYTES && self.text.len() <= MAX_DOCUMENT_BYTES {
            warn_too_large(env.logger);
        }
        let previous = Some((self.macros.as_slice(), &self.engine));
        let analysis = analyse(self.kind, &text, previous, env);
        if !Arc::ptr_eq(&self.engine, &analysis.engine) {
            self.cache = Cache::default();
        }
        self.version = version;
        self.text = text;
        self.set(analysis);
    }

    /// Analyses the same text again, for new settings: new regions and a new
    /// engine. The document does not change, so that a caller can analyse
    /// every document before it changes any.
    pub(crate) fn reanalyse(&self, env: &mut Env<'_>) -> Analysis {
        analyse(self.kind, &self.text, None, env)
    }

    /// Takes the result of [`reanalyse`](Self::reanalyse) and empties the
    /// cache.
    pub(crate) fn reconfigure(&mut self, analysis: Analysis) {
        self.cache = Cache::default();
        self.set(analysis);
    }

    fn set(&mut self, analysis: Analysis) {
        self.index = analysis.index;
        self.regions = analysis.regions;
        self.macros = analysis.macros;
        self.engine = analysis.engine;
    }
}

fn warn_too_large(logger: &Logger) {
    logger.log(Level::Warn, "a document over 16 MiB is not analysed");
}

/// `previous` is the macro set and the engine that the document has now.
fn analyse(
    kind: DocKind,
    text: &str,
    previous: Option<(&[Macro], &Arc<Engine>)>,
    env: &mut Env<'_>,
) -> Analysis {
    #[cfg(test)]
    assert!(
        env.settings.strictness != katex_complete::Strictness::Error
            || !text.contains(PANIC_WHEN_STRICT),
        "an injected panic"
    );
    let analysed = if text.len() > MAX_DOCUMENT_BYTES {
        DocKind::Off
    } else {
        kind
    };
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
    Analysis {
        index: LineIndex::new(text),
        regions: extract(analysed, text, &env.settings.markdown),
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
