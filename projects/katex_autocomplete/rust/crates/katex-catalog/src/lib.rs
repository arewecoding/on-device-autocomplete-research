//! Tables of the commands, symbols, macros and environments that a pinned
//! KaTeX version accepts.
//!
//! The tables are generated from KaTeX's own source: argument types, modes,
//! environments, delimiters, literal characters and the macros named by a
//! character (such as `~`), joined with completion data. Every table is
//! sorted by name, so lookups are binary searches and all commands sharing a
//! prefix form one slice. Regenerate them with `npm run grammar:rust`.
//!
//! ```
//! let frac = katex_catalog::command("\\frac").expect("KaTeX has \\frac");
//! assert_eq!(frac.required_args().len(), 2);
//! ```

#[rustfmt::skip]
mod generated;

/// The KaTeX version the catalog is generated from. Every grammar decision in
/// the engine is checked against this version.
pub const KATEX_VERSION: &str = "0.17.0";

/// How KaTeX parses one argument. The names are KaTeX's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgType {
    /// Parsed in math mode.
    Math,
    /// Parsed in text mode.
    Text,
    /// Parsed in the surrounding mode.
    Original,
    /// A single token, as TeX primitives take it.
    Primitive,
    /// A color name or hex code.
    Color,
    /// A dimension such as `1em`.
    Size,
    /// A URL.
    Url,
    /// Uninterpreted text.
    Raw,
    /// The contents of a horizontal box.
    Hbox,
}

/// The modes something is accepted in. Both flags can be false.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    /// Accepted in math mode.
    pub math: bool,
    /// Accepted in text mode.
    pub text: bool,
}

/// Where KaTeX defines a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The function table.
    Function,
    /// The symbol table.
    Symbol,
    /// The macro table.
    Macro,
    /// Handled directly by KaTeX's parser.
    Parser,
}

/// Ranking tier of a completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// Curated, everyday entries.
    Core,
    /// Everything else that can be offered.
    Extended,
}

/// Where an environment renders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// In inline and display math.
    Inline,
    /// In display math only.
    DisplayOnly,
    /// In neither under the strict policy.
    Unrenderable,
}

/// What to offer when completing a command or environment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Completion {
    /// Ranking tier.
    pub tier: Tier,
    /// Text to insert when snippets are not supported.
    pub insert_text: &'static str,
    /// Snippet with `${n}` tab stops, if the entry has slots.
    pub snippet: Option<&'static str>,
}

/// The definition of a macro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacroBody {
    /// The replacement text, with `#n` standing for argument `n`.
    Expansion(&'static str),
    /// KaTeX computes the replacement with code.
    Computed,
}

/// A control sequence that user input can contain.
// Each flag is an independent fact copied from KaTeX; no combination of them
// forms a state that an enum could name.
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    /// The name, including the leading backslash.
    pub name: &'static str,
    /// Where KaTeX defines it.
    pub source: Source,
    /// KaTeX's parse node type, for functions.
    pub katex_type: Option<&'static str>,
    /// All argument types, the optional ones first.
    pub args: &'static [ArgType],
    /// How many of the leading entries of `args` are optional.
    pub optional_args: u8,
    /// Modes it is accepted in.
    pub modes: Modes,
    /// Renders in display math only.
    pub display_only: bool,
    /// Splits the surrounding group, like `\over`.
    pub infix: bool,
    /// Is a TeX primitive.
    pub primitive: bool,
    /// Can be used as an argument without braces.
    pub allowed_in_argument: bool,
    /// KaTeX's symbol group in math mode, if it has a glyph there.
    pub math_symbol_group: Option<&'static str>,
    /// KaTeX's symbol group in text mode, if it has a glyph there.
    pub text_symbol_group: Option<&'static str>,
    /// The definition, for macros.
    pub macro_body: Option<MacroBody>,
    /// The command that must accompany this one, like `\egroup`.
    pub pairs_with: Option<&'static str>,
    /// Note on a command that is parsed specially, such as a macro definition
    /// or a command that KaTeX's parser handles itself.
    pub parser_note: Option<&'static str>,
    /// Catalog category.
    pub category: &'static str,
    /// Why the command must not be offered, if it is blocked.
    pub blocked: Option<&'static str>,
    /// Completion data, if the command can be offered.
    pub completion: Option<Completion>,
}

impl Command {
    /// The types of the arguments that must be given.
    #[must_use]
    pub fn required_args(&self) -> &'static [ArgType] {
        &self.args[usize::from(self.optional_args)..]
    }

    /// The types of the optional arguments, which precede the required ones.
    #[must_use]
    pub fn optional_arg_types(&self) -> &'static [ArgType] {
        &self.args[..usize::from(self.optional_args)]
    }
}

/// An environment usable with `\begin` and `\end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Environment {
    /// The name as written between the braces.
    pub name: &'static str,
    /// All argument types, the optional ones first.
    pub args: &'static [ArgType],
    /// How many of the leading entries of `args` are optional.
    pub optional_args: u8,
    /// Modes it is accepted in.
    pub modes: Modes,
    /// Where it renders.
    pub placement: Placement,
    /// Accepts `&`.
    pub columns: bool,
    /// Accepts `\\`.
    pub rows: bool,
    /// Catalog category.
    pub category: &'static str,
    /// Completion data, if the environment can be offered.
    pub completion: Option<Completion>,
}

/// A macro named by a literal character rather than a control sequence, such as
/// `~` or `≠`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharacterMacro {
    /// The character that invokes the macro.
    pub name: &'static str,
    /// Modes it is accepted in. Neither, if the strict policy rejects it.
    pub modes: Modes,
    /// The definition.
    pub body: MacroBody,
}

/// All commands, sorted by name.
#[must_use]
pub fn commands() -> &'static [Command] {
    generated::COMMANDS
}

/// All environments, sorted by name.
#[must_use]
pub fn environments() -> &'static [Environment] {
    generated::ENVIRONMENTS
}

/// All macros named by a literal character, sorted by name.
#[must_use]
pub fn character_macros() -> &'static [CharacterMacro] {
    generated::CHARACTER_MACROS
}

/// Looks up a macro named by a literal character.
#[must_use]
pub fn character_macro(name: &str) -> Option<&'static CharacterMacro> {
    let table = character_macros();
    let index = table.binary_search_by(|entry| entry.name.cmp(name)).ok()?;
    Some(&table[index])
}

/// Looks up a command by its full name, including the backslash.
#[must_use]
pub fn command(name: &str) -> Option<&'static Command> {
    let table = commands();
    let index = table.binary_search_by(|entry| entry.name.cmp(name)).ok()?;
    Some(&table[index])
}

/// Looks up an environment by name.
#[must_use]
pub fn environment(name: &str) -> Option<&'static Environment> {
    let table = environments();
    let index = table.binary_search_by(|entry| entry.name.cmp(name)).ok()?;
    Some(&table[index])
}

/// The commands whose names start with `prefix`, sorted by name.
#[must_use]
pub fn commands_with_prefix(prefix: &str) -> &'static [Command] {
    let table = commands();
    let start = table.partition_point(|entry| entry.name < prefix);
    let tail = &table[start..];
    &tail[..tail.partition_point(|entry| entry.name.starts_with(prefix))]
}

/// Whether `token` can follow `\left`, `\right`, `\middle` or `\big`.
#[must_use]
pub fn is_delimiter(token: &str) -> bool {
    contains(generated::DELIMITERS, token)
}

/// Whether `s` is a literal (non-command) symbol in math mode.
#[must_use]
pub fn is_math_character(s: &str) -> bool {
    contains(generated::MATH_CHARACTERS, s)
}

/// Whether `s` is a literal (non-command) symbol in text mode. Ligatures such
/// as `--` are single entries.
#[must_use]
pub fn is_text_character(s: &str) -> bool {
    contains(generated::TEXT_CHARACTERS, s)
}

/// Whether `s` is a literal character that KaTeX treats as a function, such as
/// a Unicode big operator.
#[must_use]
pub fn is_function_character(s: &str) -> bool {
    contains(generated::FUNCTION_CHARACTERS, s)
}

fn contains(table: &[&str], value: &str) -> bool {
    table.binary_search_by(|entry| (*entry).cmp(value)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The Rust catalog and the TypeScript profile must target the same KaTeX.
    #[test]
    fn katex_version_matches_the_generated_catalog() {
        let catalog_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../packages/katex-language-profile/data/katex-catalog.json");
        let catalog = std::fs::read_to_string(&catalog_path)
            .unwrap_or_else(|error| panic!("read {}: {error}", catalog_path.display()));
        let expected = format!("\"katexVersion\": \"{KATEX_VERSION}\"");
        assert!(
            catalog.contains(&expected),
            "katex-catalog.json does not target KaTeX {KATEX_VERSION}"
        );
    }

    #[test]
    fn generated_tables_target_the_pinned_katex() {
        assert_eq!(generated::GENERATED_KATEX_VERSION, KATEX_VERSION);
    }

    fn assert_strictly_ascending<'a>(label: &str, names: impl IntoIterator<Item = &'a str>) {
        let names: Vec<&str> = names.into_iter().collect();
        assert!(!names.is_empty(), "{label} is empty");
        for pair in names.windows(2) {
            assert!(pair[0] < pair[1], "{label}: {:?} >= {:?}", pair[0], pair[1]);
        }
    }

    #[test]
    fn tables_are_sorted_without_duplicates() {
        assert_strictly_ascending("commands", commands().iter().map(|entry| entry.name));
        assert_strictly_ascending("environments", environments().iter().map(|e| e.name));
        assert_strictly_ascending(
            "character macros",
            character_macros().iter().map(|e| e.name),
        );
        for (label, table) in [
            ("delimiters", generated::DELIMITERS),
            ("math characters", generated::MATH_CHARACTERS),
            ("text characters", generated::TEXT_CHARACTERS),
            ("function characters", generated::FUNCTION_CHARACTERS),
        ] {
            assert_strictly_ascending(label, table.iter().copied());
        }
    }

    fn known(name: &str) -> &'static Command {
        command(name).unwrap_or_else(|| panic!("missing command {name}"))
    }

    fn known_environment(name: &str) -> &'static Environment {
        environment(name).unwrap_or_else(|| panic!("missing environment {name}"))
    }

    fn tier_of(name: &str) -> Option<Tier> {
        known(name).completion.map(|completion| completion.tier)
    }

    #[test]
    fn argument_shapes() {
        assert_eq!(known("\\frac").required_args().len(), 2);
        assert_eq!(known("\\frac").optional_arg_types(), []);
        assert_eq!(known("\\sqrt").optional_arg_types().len(), 1);
        assert_eq!(known("\\sqrt").required_args().len(), 1);
        assert_eq!(
            known("\\genfrac").args,
            [
                ArgType::Math,
                ArgType::Math,
                ArgType::Size,
                ArgType::Text,
                ArgType::Math,
                ArgType::Math,
            ]
        );
        assert_eq!(known("\\left").args, [ArgType::Primitive]);
        assert!(known("\\over").infix);
    }

    #[test]
    fn completion_and_policy() {
        assert!(known("\\href").blocked.is_some());
        assert!(known("\\href").completion.is_none());
        assert_eq!(tier_of("\\alpha"), Some(Tier::Core));
        assert_eq!(tier_of("\\dfrac"), Some(Tier::Extended));
        assert_eq!(
            known("\\R").macro_body,
            Some(MacroBody::Expansion("\\mathbb{R}"))
        );
        assert!(known("\\tag").display_only);
    }

    #[test]
    fn environment_facts() {
        assert_eq!(known_environment("align").placement, Placement::DisplayOnly);
        assert_eq!(known_environment("aligned").placement, Placement::Inline);
        assert!(!known_environment("subarray").columns);
        assert!(environment("nonexistent").is_none());
    }

    #[test]
    fn membership() {
        assert!(is_delimiter("\\langle"));
        assert!(!is_delimiter("x"));
        assert!(is_math_character("+"));
        assert!(!is_math_character("\\alpha"));
        assert!(is_text_character("--"));
        assert!(is_function_character("\u{2211}"));
    }

    fn known_character_macro(name: &str) -> &'static CharacterMacro {
        character_macro(name).unwrap_or_else(|| panic!("missing character macro {name}"))
    }

    #[test]
    fn character_macro_facts() {
        assert!(is_math_character("~"));
        assert!(is_text_character("~"));
        assert!(matches!(
            known_character_macro("~").body,
            MacroBody::Expansion(_)
        ));
        assert!(is_math_character("\u{2260}"));
        // The strict policy accepts the registered sign in text mode only.
        assert_eq!(
            known_character_macro("\u{AE}").modes,
            Modes {
                math: false,
                text: true
            }
        );
        assert!(!is_math_character("\u{AE}"));
        assert!(is_text_character("\u{AE}"));
        assert_eq!(character_macro("x"), None);
    }

    #[test]
    fn specially_parsed_commands() {
        let tmspace = known("\\tmspace");
        assert_eq!(
            tmspace.modes,
            Modes {
                math: true,
                text: true
            }
        );
        assert_eq!(
            tmspace.args,
            [ArgType::Original, ArgType::Size, ArgType::Size]
        );
        for name in ["\\newcommand", "\\renewcommand", "\\providecommand"] {
            assert_eq!(
                known(name).required_args(),
                [ArgType::Raw, ArgType::Raw],
                "{name}"
            );
            assert!(known(name).parser_note.is_some(), "{name}");
        }
        assert!(known("\\def").parser_note.is_some());
    }

    #[test]
    fn prefix_lookup() {
        let matches = commands_with_prefix("\\df");
        assert!(matches.iter().any(|entry| entry.name == "\\dfrac"));
        assert!(matches.iter().all(|entry| entry.name.starts_with("\\df")));
        assert_eq!(commands_with_prefix("\\zzzz"), []);
        assert_eq!(commands_with_prefix("").len(), commands().len());
        assert!(command("\\nonexistent").is_none());
    }
}
