//! Settings: the lenient parse, the layering and the engine build with macro
//! isolation (design 11).
//!
//! No warning quotes a value: only keys and macro names.

use std::collections::{BTreeSet, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Duration;

use katex_complete::{Definitions, Engine, EngineConfig, Macro, MacroError, Strictness};
use serde_json::{Map, Value};

use crate::log::Level;
use crate::regions::RegionSettings;
use crate::validate::validate;

/// Every setting the parser knows, nested keys with a dot.
#[doc(hidden)]
pub const KNOWN_KEYS: &[&str] = &[
    "strictness",
    "definitions",
    "macros",
    "maxCandidates",
    "diagnostics.enable",
    "diagnostics.delay",
    "markdown.mathFences",
    "markdown.brackets",
    "latex.harvestMacros",
    "logLevel",
];

/// The settings in force.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Settings {
    pub strictness: Strictness,
    pub definitions: Definitions,
    pub macros: Vec<Macro>,
    pub max_candidates: usize,
    pub diagnostics_enable: bool,
    pub diagnostics_delay: Duration,
    /// `markdown.mathFences` and `markdown.brackets`.
    pub markdown: RegionSettings,
    /// `latex.harvestMacros`.
    pub harvest_macros: bool,
    pub log_level: Level,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            strictness: Strictness::default(),
            definitions: Definitions::default(),
            macros: Vec::new(),
            max_candidates: 20,
            diagnostics_enable: true,
            diagnostics_delay: Duration::from_millis(300),
            markdown: RegionSettings::default(),
            harvest_macros: true,
            log_level: Level::Warn,
        }
    }
}

/// The result of a parse.
#[derive(Debug, Default)]
pub(crate) struct Parsed {
    pub settings: Settings,
    /// One line for each field that fell back to its default.
    pub warnings: Vec<String>,
    /// Keys that the parser does not know.
    pub unknown: Vec<String>,
}

/// Layers the defaults, `initializationOptions` and the latest pushed
/// `katex` object. It never fails.
///
/// Each key is taken from the highest layer that has it. A bad value there
/// gives the default, not the value of a lower layer. `macros` is one value:
/// layers do not merge its entries.
pub(crate) fn parse(initialization: Option<&Value>, pushed: Option<&Value>) -> Parsed {
    let mut warnings = Vec::new();
    let mut layers = Vec::new();
    // The highest layer first.
    for layer in [pushed, initialization].into_iter().flatten() {
        match layer {
            Value::Object(map) => layers.push(map),
            Value::Null => {}
            _ => add(
                &mut warnings,
                "katex: the settings are not an object; they are ignored".to_owned(),
            ),
        }
    }
    let unknown = unknown_keys(&layers);
    let mut reader = Reader { layers, warnings };
    let settings = reader.settings();
    Parsed {
        settings,
        warnings: reader.warnings,
        unknown,
    }
}

/// Appends `line` unless it is already there.
fn add(lines: &mut Vec<String>, line: String) {
    if !lines.contains(&line) {
        lines.push(line);
    }
}

/// Whether `key` holds nested keys.
fn is_group(key: &str) -> bool {
    KNOWN_KEYS
        .iter()
        .any(|known| known.split_once('.').is_some_and(|(group, _)| group == key))
}

/// Each unknown key once, sorted.
fn unknown_keys(layers: &[&Map<String, Value>]) -> Vec<String> {
    let mut unknown = BTreeSet::new();
    for layer in layers {
        for (key, value) in *layer {
            if is_group(key) {
                for sub in value.as_object().into_iter().flat_map(Map::keys) {
                    let path = format!("{key}.{sub}");
                    if !KNOWN_KEYS.contains(&path.as_str()) {
                        unknown.insert(path);
                    }
                }
            } else if key.contains('.') || !KNOWN_KEYS.contains(&key.as_str()) {
                // A dotted key is not how a nested setting is written.
                unknown.insert(key.clone());
            }
        }
    }
    unknown.into_iter().collect()
}

struct Reader<'a> {
    /// The highest layer first.
    layers: Vec<&'a Map<String, Value>>,
    warnings: Vec<String>,
}

impl<'a> Reader<'a> {
    /// The value of `path` in the highest layer that has it. A group that is
    /// not an object hides the layers below, and is warned about only when a
    /// lookup gets to it: a group that higher layers cover does not matter.
    fn find(&mut self, path: &str) -> Option<&'a Value> {
        for &layer in &self.layers {
            let found = match path.split_once('.') {
                None => layer.get(path),
                Some((group, key)) => match layer.get(group) {
                    None => None,
                    Some(Value::Object(map)) => map.get(key),
                    Some(_) => {
                        add(
                            &mut self.warnings,
                            format!("katex.{group}: expected an object; using the defaults"),
                        );
                        return None;
                    }
                },
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// Sets `target` if `path` is present and `read` accepts it.
    fn field<T>(
        &mut self,
        path: &str,
        expected: &str,
        target: &mut T,
        read: impl FnOnce(&'a Value) -> Option<T>,
    ) {
        let Some(value) = self.find(path) else {
            return;
        };
        match read(value) {
            Some(read) => *target = read,
            None => self.warnings.push(format!(
                "katex.{path}: expected {expected}; using the default"
            )),
        }
    }

    fn settings(&mut self) -> Settings {
        let mut settings = Settings::default();
        self.field(
            "strictness",
            "\"default\" or \"error\"",
            &mut settings.strictness,
            |value| match value.as_str()? {
                "default" => Some(Strictness::Default),
                "error" => Some(Strictness::Error),
                _ => None,
            },
        );
        self.field(
            "definitions",
            "\"allow\" or \"refuse\"",
            &mut settings.definitions,
            |value| match value.as_str()? {
                "allow" => Some(Definitions::Allow),
                "refuse" => Some(Definitions::Refuse),
                _ => None,
            },
        );
        self.macros(&mut settings.macros);
        self.field(
            "maxCandidates",
            "a whole number from 1 to 50",
            &mut settings.max_candidates,
            |value| {
                let count = usize::try_from(value.as_u64()?).ok()?;
                (1..=50).contains(&count).then_some(count)
            },
        );
        self.field(
            "diagnostics.enable",
            "true or false",
            &mut settings.diagnostics_enable,
            Value::as_bool,
        );
        self.field(
            "diagnostics.delay",
            "a whole number of milliseconds from 0 to 5000",
            &mut settings.diagnostics_delay,
            |value| {
                let delay = value.as_u64().filter(|delay| *delay <= 5000)?;
                Some(Duration::from_millis(delay))
            },
        );
        self.field(
            "markdown.mathFences",
            "a list of strings",
            &mut settings.markdown.math_fences,
            |value| {
                let words = value.as_array()?.iter();
                words.map(|word| word.as_str().map(str::to_owned)).collect()
            },
        );
        self.field(
            "markdown.brackets",
            "true or false",
            &mut settings.markdown.brackets,
            Value::as_bool,
        );
        self.field(
            "latex.harvestMacros",
            "true or false",
            &mut settings.harvest_macros,
            Value::as_bool,
        );
        self.field(
            "logLevel",
            "\"error\", \"warn\", \"info\" or \"debug\"",
            &mut settings.log_level,
            |value| match value.as_str()? {
                "error" => Some(Level::Error),
                "warn" => Some(Level::Warn),
                "info" => Some(Level::Info),
                "debug" => Some(Level::Debug),
                _ => None,
            },
        );
        settings
    }

    /// `KaTeX`'s own shape: an object from names to replacement texts.
    fn macros(&mut self, target: &mut Vec<Macro>) {
        let mut entries = None;
        self.field(
            "macros",
            "an object from macro names to strings",
            &mut entries,
            |value| value.as_object().map(Some),
        );
        for (name, expansion) in entries.into_iter().flatten() {
            match expansion.as_str() {
                Some(expansion) => target.push(Macro::new(name.as_str(), expansion)),
                None => self.warnings.push(format!(
                    "katex.macros: `{name}` is not a string; it is dropped"
                )),
            }
        }
    }
}

/// An engine with the settings' strictness and definitions and with `macros`,
/// and the names of the macros that had to be dropped. `macros` is
/// `settings.macros` for Markdown and the merged set for a LaTeX document.
///
/// # Errors
///
/// A macro error that dropping the named macro does not cure.
pub(crate) fn build_engine(
    settings: &Settings,
    macros: Vec<Macro>,
) -> Result<(Engine, Vec<String>), MacroError> {
    drop_until_built(macros, |macros| compile(settings, macros))
}

/// Runs `build`, dropping the macros that make it fail.
fn drop_until_built<T>(
    mut macros: Vec<Macro>,
    mut build: impl FnMut(&[Macro]) -> Result<T, MacroError>,
) -> Result<(T, Vec<String>), MacroError> {
    let mut dropped = Vec::new();
    let mut result = build(&macros);
    if result.is_err() {
        // All the macros that are bad alone go at once, so that many of them
        // do not cost a build each.
        let before = macros.len();
        let mut seen = HashSet::new();
        macros.retain(|one| {
            let good = validate(one).is_ok();
            if !good && seen.insert(one.name.clone()) {
                dropped.push(one.name.clone());
            }
            good
        });
        if macros.len() < before {
            result = build(&macros);
        }
    }
    loop {
        let error = match result {
            Ok(value) => return Ok((value, dropped)),
            Err(error) => error,
        };
        // What is left fails only together, as a name that stands twice.
        let (MacroError::Name(name)
        | MacroError::Reserved(name)
        | MacroError::Body(name)
        | MacroError::Parameters(name)) = &error
        else {
            return Err(error);
        };
        let before = macros.len();
        macros.retain(|one| one.name != *name);
        if macros.len() == before {
            return Err(error);
        }
        add(&mut dropped, name.clone());
        result = build(&macros);
    }
}

/// One build. A panic of the engine counts as a body that cannot be read.
fn compile(settings: &Settings, macros: &[Macro]) -> Result<Engine, MacroError> {
    let config = EngineConfig::default()
        .with_strictness(settings.strictness)
        .with_definitions(settings.definitions)
        .with_macros(macros.to_vec());
    catch_unwind(AssertUnwindSafe(|| Engine::new(config)))
        .unwrap_or_else(|_| Err(MacroError::Body(String::new())))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use katex_complete::{CheckRequest, Definitions, Engine, EngineConfig, Macro, Strictness};
    use serde_json::{Value, json};

    use super::{KNOWN_KEYS, Parsed, Settings, build_engine, drop_until_built, parse};
    use crate::log::Level;

    fn one(options: &Value) -> Parsed {
        parse(Some(options), None)
    }

    /// `{path: value}`, nested at the dot.
    fn object(path: &str, value: &Value) -> Value {
        match path.split_once('.') {
            Some((group, key)) => json!({ group: { key: value } }),
            None => json!({ path: value }),
        }
    }

    /// One valid value of each key, not the default.
    fn valid() -> Vec<(&'static str, Value, Settings)> {
        let base = Settings::default;
        let mut fences = base();
        fences.markdown.math_fences = vec!["tex".to_owned()];
        let mut brackets = base();
        brackets.markdown.brackets = false;
        vec![
            (
                "strictness",
                json!("error"),
                Settings {
                    strictness: Strictness::Error,
                    ..base()
                },
            ),
            (
                "definitions",
                json!("refuse"),
                Settings {
                    definitions: Definitions::Refuse,
                    ..base()
                },
            ),
            (
                "macros",
                json!({"\\RR": "\\mathbb{R}"}),
                Settings {
                    macros: vec![Macro::new("\\RR", "\\mathbb{R}")],
                    ..base()
                },
            ),
            (
                "maxCandidates",
                json!(50),
                Settings {
                    max_candidates: 50,
                    ..base()
                },
            ),
            (
                "diagnostics.enable",
                json!(false),
                Settings {
                    diagnostics_enable: false,
                    ..base()
                },
            ),
            (
                "diagnostics.delay",
                json!(0),
                Settings {
                    diagnostics_delay: Duration::ZERO,
                    ..base()
                },
            ),
            ("markdown.mathFences", json!(["tex"]), fences),
            ("markdown.brackets", json!(false), brackets),
            (
                "latex.harvestMacros",
                json!(false),
                Settings {
                    harvest_macros: false,
                    ..base()
                },
            ),
            (
                "logLevel",
                json!("debug"),
                Settings {
                    log_level: Level::Debug,
                    ..base()
                },
            ),
        ]
    }

    #[test]
    fn each_field_valid() {
        let keys: Vec<_> = valid().iter().map(|row| row.0).collect();
        assert_eq!(keys, KNOWN_KEYS);
        for (path, value, expected) in valid() {
            let found = one(&object(path, &value));
            assert_eq!(found.settings, expected, "{path}");
            assert_eq!(found.warnings.len(), 0, "{path}");
            assert_eq!(found.unknown.len(), 0, "{path}");
        }
    }

    #[test]
    fn each_field_invalid() {
        let bad = [
            ("strictness", json!("warn")),
            ("strictness", json!(1)),
            ("definitions", json!("Allow")),
            ("macros", json!(["\\RR"])),
            ("maxCandidates", json!(0)),
            ("maxCandidates", json!(51)),
            ("maxCandidates", json!(-1)),
            ("maxCandidates", json!(2.5)),
            ("maxCandidates", json!("20")),
            ("diagnostics.enable", json!("true")),
            ("diagnostics.delay", json!(5001)),
            ("diagnostics.delay", json!(-1)),
            ("markdown.mathFences", json!("math")),
            ("markdown.mathFences", json!(["math", 1])),
            ("markdown.brackets", json!(null)),
            ("latex.harvestMacros", json!(0)),
            ("logLevel", json!("trace")),
        ];
        for (path, value) in bad {
            let found = one(&object(path, &value));
            assert_eq!(found.settings, Settings::default(), "{path}");
            assert_eq!(found.warnings.len(), 1, "{path}");
            assert!(found.warnings[0].starts_with(&format!("katex.{path}: ")));
        }
    }

    #[test]
    fn missing_fields_and_layers() {
        for options in [json!({}), json!({"diagnostics": {}}), json!(null)] {
            let found = one(&options);
            assert_eq!(found.settings, Settings::default());
            assert_eq!(found.warnings.len() + found.unknown.len(), 0);
        }
        let found = parse(None, None);
        assert_eq!(found.settings, Settings::default());
        assert_eq!(found.warnings.len(), 0);
        for options in [json!(3), json!([])] {
            let found = one(&options);
            assert_eq!(found.settings, Settings::default());
            assert_eq!(found.warnings.len(), 1);
        }
    }

    #[test]
    fn a_wrong_group_is_one_warning() {
        let found = one(&json!({"diagnostics": false, "maxCandidates": 3}));
        assert_eq!(found.settings.max_candidates, 3);
        assert!(found.settings.diagnostics_enable);
        assert_eq!(found.warnings.len(), 1);
    }

    #[test]
    fn a_covered_wrong_group_is_not_warned_about() {
        let init = json!({"diagnostics": 5});
        let all = json!({"diagnostics": {"enable": true, "delay": 10}});
        let found = parse(Some(&init), Some(&all));
        assert_eq!(found.warnings.len(), 0);
        assert_eq!(found.settings.diagnostics_delay, Duration::from_millis(10));
        // A key that the push leaves out still gets to the wrong group.
        let part = json!({"diagnostics": {"delay": 10}});
        assert_eq!(parse(Some(&init), Some(&part)).warnings.len(), 1);
    }

    #[test]
    fn many_entries_take_linear_time() {
        const COUNT: usize = 40_000;
        let mut options: serde_json::Map<String, Value> =
            (0..COUNT).map(|i| (format!("k{i}"), json!(1))).collect();
        let macros: serde_json::Map<String, Value> =
            (0..COUNT).map(|i| (format!("\\m{i}"), json!(1))).collect();
        options.insert("macros".to_owned(), macros.into());
        let bad: Vec<_> = (0..COUNT)
            .map(|i| Macro::new(format!("m{i}"), "x"))
            .collect();
        let started = Instant::now();
        let found = one(&options.into());
        let (_, dropped) =
            build_engine(&Settings::default(), bad).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(found.unknown.len(), COUNT);
        assert_eq!(found.warnings.len(), COUNT);
        assert_eq!(dropped.len(), COUNT);
        // Quadratic de-duplication takes over a minute here in a debug build.
        assert!(started.elapsed() < Duration::from_secs(20));
    }

    #[test]
    fn no_set_of_macros_is_built_twice() {
        let macros = vec![Macro::new("\\a", "x"), Macro::new("\\a", "z")];
        let mut builds = Vec::new();
        let (_, dropped) = drop_until_built(macros, |macros| {
            builds.push(macros.len());
            Engine::new(EngineConfig::default().with_macros(macros.to_vec()))
        })
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(dropped, ["\\a"]);
        assert_eq!(builds, [2, 0]);
    }

    #[test]
    fn unknown_keys() {
        let options = json!({
            "maxCandidate": 3,
            "diagnostics.delay": 5,
            "diagnostics": {"debounce": 1},
        });
        let found = parse(Some(&options), Some(&options));
        assert_eq!(found.settings, Settings::default());
        assert_eq!(found.warnings.len(), 0);
        assert_eq!(
            found.unknown,
            ["diagnostics.debounce", "diagnostics.delay", "maxCandidate"]
        );
    }

    #[test]
    fn layering() {
        let init = json!({
            "maxCandidates": 3,
            "diagnostics": {"enable": false, "delay": 10},
            "macros": {"\\RR": "R"},
            "strictness": "error",
        });
        let pushed = json!({
            "diagnostics": {"delay": 20},
            "macros": {"\\ZZ": "Z"},
            "strictness": "loud",
        });
        let found = parse(Some(&init), Some(&pushed));
        let settings = found.settings;
        assert_eq!(settings.max_candidates, 3);
        assert!(!settings.diagnostics_enable);
        assert_eq!(settings.diagnostics_delay, Duration::from_millis(20));
        assert_eq!(settings.macros, [Macro::new("\\ZZ", "Z")]);
        // A bad value in the higher layer gives the default.
        assert_eq!(settings.strictness, Strictness::Default);
        assert_eq!(found.warnings.len(), 1);
        // A push replaces the previous push, not the initialization.
        let next = parse(Some(&init), Some(&json!({})));
        assert_eq!(next.settings.diagnostics_delay, Duration::from_millis(10));
        assert_eq!(next.settings.strictness, Strictness::Error);
    }

    #[test]
    fn no_warning_quotes_a_value() {
        const CANARY: &str = "KATEX-CANARY-7f3a";
        let found = one(&json!({
            "strictness": CANARY,
            "maxCandidates": CANARY,
            "markdown": CANARY,
            "logLevel": CANARY,
            "macros": {"\\a": [CANARY]},
        }));
        assert_eq!(found.warnings.len(), 5);
        assert!(found.warnings.iter().all(|line| !line.contains(CANARY)));
        let mut settings = one(&json!({"macros": {"\\b": format!("{{{CANARY}")}})).settings;
        let macros = std::mem::take(&mut settings.macros);
        let (_, dropped) = build_engine(&settings, macros).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(dropped, ["\\b"]);
    }

    fn accepts(engine: &Engine, source: &str) -> bool {
        let found = engine.check(&CheckRequest::new(source));
        found.is_ok_and(|result| result.diagnostics.is_empty())
    }

    #[test]
    fn the_build_drops_only_bad_macros() {
        let macros = vec![
            Macro::new("\\RR", "\\mathbb{R}"),
            Macro::new("RR", "x"),
            Macro::new("\\phantom", "x"),
            Macro::new("\\bad", "{"),
            Macro::new("\\ZZ", "\\mathbb{Z}"),
        ];
        let (engine, dropped) =
            build_engine(&Settings::default(), macros).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(dropped, ["RR", "\\phantom", "\\bad"]);
        assert!(accepts(&engine, "\\RR \\ZZ"));
        assert!(!accepts(&engine, "\\bad"));
    }

    #[test]
    fn a_name_that_stands_twice_is_dropped() {
        let macros = vec![
            Macro::new("\\a", "x"),
            Macro::new("\\b", "y"),
            Macro::new("\\a", "z"),
        ];
        let (engine, dropped) =
            build_engine(&Settings::default(), macros).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(dropped, ["\\a"]);
        assert!(accepts(&engine, "\\b"));
        assert!(!accepts(&engine, "\\a"));
    }

    #[test]
    fn the_engine_has_the_settings() {
        let settings = Settings {
            definitions: Definitions::Refuse,
            ..Settings::default()
        };
        let (engine, dropped) =
            build_engine(&settings, Vec::new()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(dropped.len(), 0);
        assert!(!accepts(&engine, "\\def\\x{1}"));
        // A comment in math is reported only by a strict engine.
        assert!(accepts(&engine, "a % c"));
        let strict = Settings {
            strictness: Strictness::Error,
            ..Settings::default()
        };
        let (engine, _) = build_engine(&strict, Vec::new()).unwrap_or_else(|e| panic!("{e}"));
        assert!(!accepts(&engine, "a % c"));
    }
}
