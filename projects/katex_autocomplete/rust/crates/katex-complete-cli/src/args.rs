//! The command line, parsed by hand.

use std::ffi::OsString;

use katex_complete::grammar::{Definitions, Strictness};
use katex_complete::{Macro, MathMode, PositionEncoding, Span, TriggerKind};

/// What `--help` prints.
pub const HELP: &str = "\
Completion, analysis and checking of KaTeX math, printed as JSON.

Usage:
  katex-complete complete|analyze|check [OPTIONS] (SOURCE | --stdin)
  katex-complete complete --request-json < request.json

Commands:
  complete   the candidates at the cursor or selection
  analyze    the grammar state at the cursor
  check      the errors of a whole formula

Options:
  --cursor N               the cursor (complete, analyze)
  --selection A:B          the selection (complete)
  --encoding utf8|utf16    how positions are counted (default utf8)
  --display                display math (default inline)
  --strict default|error   KaTeX's strict setting
  --max N                  the most candidates (complete, default 5)
  --invoked                completion was asked for, not typed (complete)
  --macro NAME=EXPANSION   a host macro, such as '\\RR=\\mathbb{R}'; repeatable,
                           with #1 to #9 for the parameters
  --refuse-definitions     refuse \\def, \\newcommand and the other commands that
                           define
  --stdin                  read SOURCE from stdin; complete and analyze drop
                           its last line break
  --request-json           read a completion request from stdin; only --strict,
                           --macro and --refuse-definitions go with it
  --                       what follows is SOURCE
  -h, --help               print this text

Without --cursor or --selection, complete and analyze put the cursor at a
\u{2038} (U+2038) in SOURCE and remove it, or else at the end.

Exit codes: 0 ok, 1 check found errors, 2 usage or macro error.
";

/// Marks the cursor in a source.
const CARET: char = '\u{2038}';

/// What to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Complete,
    Analyze,
    Check,
}

/// Where the formula comes from.
#[derive(Debug)]
pub enum Input {
    Argument(String),
    Stdin,
    RequestJson,
}

/// A parsed command line.
#[derive(Debug)]
pub struct Args {
    pub command: Command,
    pub input: Input,
    cursor: Option<usize>,
    selection: Option<Span>,
    pub encoding: PositionEncoding,
    pub mode: MathMode,
    pub strictness: Strictness,
    pub max: Option<usize>,
    pub trigger: TriggerKind,
    pub macros: Vec<Macro>,
    pub definitions: Definitions,
}

impl Args {
    /// The arguments after the program name; `None` asks for the help text.
    pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Option<Self>, String> {
        Given::read(args)?.map(Given::check).transpose()
    }

    /// The formula without its cursor mark, and the selection in the units of
    /// the encoding: the one asked for, the mark, or the end. For a command
    /// that has a cursor.
    pub fn place(&self, mut source: String) -> Result<(String, Span), String> {
        let units = |text: &str| self.encoding.from_byte(text, text.len());
        let given = self.selection.map(|s| (s.start as usize, s.end as usize));
        let (start, end) = if let Some(found) = given.or(self.cursor.map(|c| (c, c))) {
            found
        } else if let Some(byte) = source.find(CARET) {
            source.remove(byte);
            if source.contains(CARET) {
                return Err(format!("more than one {CARET} in SOURCE"));
            }
            let at = units(&source[..byte]);
            (at, at)
        } else {
            let at = units(&source);
            (at, at)
        };
        let length = units(&source);
        if end > length {
            return Err(format!(
                "position {end} is past the end of the source, at {length}"
            ));
        }
        let offset = |at: usize| u32::try_from(at).map_err(|_| "the source is too long".to_owned());
        let selection = Span {
            start: offset(start)?,
            end: offset(end)?,
        };
        Ok((source, selection))
    }
}

/// What the command line says, before the options are weighed together.
#[derive(Default)]
struct Given {
    command: Option<Command>,
    source: Option<String>,
    request_json: bool,
    cursor: Option<usize>,
    selection: Option<Span>,
    encoding: Option<PositionEncoding>,
    strictness: Option<Strictness>,
    max: Option<usize>,
    macros: Vec<Macro>,
    refuse_definitions: bool,
    /// The options given that `--request-json` does not take.
    own: Vec<String>,
}

impl Given {
    fn read(args: impl IntoIterator<Item = OsString>) -> Result<Option<Self>, String> {
        let mut args = args.into_iter().map(|arg| {
            arg.into_string()
                .map_err(|arg| format!("argument {arg:?} is not Unicode"))
        });
        let mut given = Self::default();
        let mut options = true;
        while let Some(arg) = args.next() {
            let arg = arg?;
            if options && (arg == "-h" || arg == "--help") {
                return Ok(None);
            }
            if options && arg == "--" {
                options = false;
            } else if options && arg.starts_with("--") {
                given.option(arg, &mut args)?;
            } else {
                given.word(arg)?;
            }
        }
        Ok(Some(given))
    }

    /// The command, then the source.
    fn word(&mut self, word: String) -> Result<(), String> {
        if self.command.is_none() {
            self.command = Some(match word.as_str() {
                "complete" => Command::Complete,
                "analyze" => Command::Analyze,
                "check" => Command::Check,
                _ => return Err(format!("unknown command `{word}`")),
            });
        } else if self.source.replace(word).is_some() {
            return Err("more than one SOURCE".to_owned());
        }
        Ok(())
    }

    /// One option, with its value from `rest` if it takes one.
    fn option(
        &mut self,
        name: String,
        rest: &mut impl Iterator<Item = Result<String, String>>,
    ) -> Result<(), String> {
        let mut value = || {
            rest.next()
                .unwrap_or_else(|| Err(format!("{name} needs a value")))
        };
        match name.as_str() {
            // Only whether these are given matters, which `own` records.
            "--stdin" | "--display" | "--invoked" => {}
            "--request-json" => self.request_json = true,
            "--refuse-definitions" => self.refuse_definitions = true,
            "--cursor" => set(&mut self.cursor, number(&name, &value()?)?, &name)?,
            "--selection" => set(&mut self.selection, range(&value()?)?, &name)?,
            "--max" => set(&mut self.max, number(&name, &value()?)?, &name)?,
            "--encoding" => {
                let found = match value()?.as_str() {
                    "utf8" => PositionEncoding::Utf8,
                    "utf16" => PositionEncoding::Utf16,
                    other => return Err(format!("unknown encoding `{other}`")),
                };
                set(&mut self.encoding, found, &name)?;
            }
            "--strict" => {
                let found = match value()?.as_str() {
                    "default" => Strictness::Default,
                    "error" => Strictness::Error,
                    other => return Err(format!("unknown strictness `{other}`")),
                };
                set(&mut self.strictness, found, &name)?;
            }
            "--macro" => self.macros.push(definition(&value()?)?),
            _ => return Err(format!("unknown option `{name}`")),
        }
        // These configure the engine, or ask for a request on stdin.
        if !matches!(
            name.as_str(),
            "--request-json" | "--strict" | "--macro" | "--refuse-definitions"
        ) {
            self.own.push(name);
        }
        Ok(())
    }

    fn has(&self, name: &str) -> bool {
        self.own.iter().any(|option| option == name)
    }

    /// Refuses the options that do not go together.
    fn check(self) -> Result<Args, String> {
        let command = self.command.ok_or("no command")?;
        let only = |allowed: &[Command], name: &str| {
            if self.has(name) && !allowed.contains(&command) {
                Err(format!("{name} does not go with this command"))
            } else {
                Ok(())
            }
        };
        only(&[Command::Complete, Command::Analyze], "--cursor")?;
        only(&[Command::Complete], "--selection")?;
        only(&[Command::Complete], "--max")?;
        only(&[Command::Complete], "--invoked")?;
        if self.cursor.is_some() && self.selection.is_some() {
            return Err("--cursor and --selection exclude each other".to_owned());
        }
        let (stdin, display, invoked) = (
            self.has("--stdin"),
            self.has("--display"),
            self.has("--invoked"),
        );
        let input = if self.request_json {
            if command != Command::Complete {
                return Err("--request-json goes with complete only".to_owned());
            }
            if let Some(option) = self.own.first() {
                return Err(format!("{option} does not go with --request-json"));
            }
            if self.source.is_some() {
                return Err("--request-json takes no SOURCE".to_owned());
            }
            Input::RequestJson
        } else {
            match (self.source, stdin) {
                (Some(source), false) => Input::Argument(source),
                (None, true) => Input::Stdin,
                (Some(_), true) => return Err("both SOURCE and --stdin".to_owned()),
                (None, false) => return Err("no SOURCE".to_owned()),
            }
        };
        Ok(Args {
            command,
            input,
            cursor: self.cursor,
            selection: self.selection,
            encoding: self.encoding.unwrap_or_default(),
            mode: if display {
                MathMode::Display
            } else {
                MathMode::Inline
            },
            strictness: self.strictness.unwrap_or_default(),
            max: self.max,
            trigger: if invoked {
                TriggerKind::Invoked
            } else {
                TriggerKind::Automatic
            },
            macros: self.macros,
            definitions: if self.refuse_definitions {
                Definitions::Refuse
            } else {
                Definitions::Allow
            },
        })
    }
}

/// Fills an option that may be given once.
fn set<T>(slot: &mut Option<T>, value: T, name: &str) -> Result<(), String> {
    match slot.replace(value) {
        None => Ok(()),
        Some(_) => Err(format!("{name} is given twice")),
    }
}

fn number(name: &str, text: &str) -> Result<usize, String> {
    text.parse()
        .map_err(|_| format!("{name} takes a number, not `{text}`"))
}

/// `A:B` with `A` not after `B`.
fn range(text: &str) -> Result<Span, String> {
    let error = || format!("--selection takes A:B, not `{text}`");
    let (start, end) = text.split_once(':').ok_or_else(error)?;
    let start = start.parse().map_err(|_| error())?;
    let end = end.parse().map_err(|_| error())?;
    if start > end {
        return Err(format!("--selection `{text}` ends before it starts"));
    }
    Ok(Span { start, end })
}

/// `NAME=EXPANSION`. The character after a leading `\` belongs to the name, so
/// that `\=` can be defined.
fn definition(text: &str) -> Result<Macro, String> {
    let from = match text.strip_prefix('\\') {
        Some(rest) => 1 + rest.chars().next().map_or(0, char::len_utf8),
        None => 0,
    };
    match text[from..].find('=') {
        Some(at) if from + at > 0 => {
            let (name, expansion) = text.split_at(from + at);
            Ok(Macro::new(name, &expansion[1..]))
        }
        _ => Err(format!("--macro takes NAME=EXPANSION, not `{text}`")),
    }
}
