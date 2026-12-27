//! `katex-complete`: the completion engine of `katex-complete` on the command
//! line, for debugging and scripts (`docs/rust-engine-design.md`, section 11).
//!
//! Each command prints one JSON object with `schemaVersion` 1, in the serde
//! form of the library's types. `--help` lists the options.

mod args;

use std::fmt::Write as _;
use std::io::{self, Read, Write};
use std::process::ExitCode;

use args::{Args, Command, HELP, Input};
use katex_complete::grammar::Mode;
use katex_complete::{AnalyzeRequest, CheckRequest, CompletionRequest, Engine, EngineConfig};

/// The version of the output's shape.
const SCHEMA_VERSION: u8 = 1;
/// `check` found errors.
const INVALID: u8 = 1;
/// A usage, input or macro error.
const USAGE: u8 = 2;

/// A value as pretty-printed JSON. A macro, because naming its bound would
/// take a dependency on `serde`.
macro_rules! json {
    ($value:expr) => {
        serde_json::to_string_pretty($value).map_err(|error| error.to_string())
    };
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            // Nothing is left to do if stderr is closed too.
            let _ = writeln!(io::stderr().lock(), "katex-complete: {message}");
            ExitCode::from(USAGE)
        }
    }
}

fn run() -> Result<u8, String> {
    let Some(args) = Args::parse(std::env::args_os().skip(1))? else {
        print(HELP)?;
        return Ok(0);
    };
    let config = EngineConfig::default()
        .with_strictness(args.strictness)
        .with_macros(args.macros.clone());
    let engine = Engine::new(config).map_err(|error| error.to_string())?;
    let source = match &args.input {
        Input::Argument(source) => source.clone(),
        Input::Stdin => {
            let mut text = stdin()?;
            // The line break that a shell or an editor adds would take the
            // default cursor. `check` has none, and judges every character:
            // the break ends a comment, and makes a lone `\` a control symbol.
            if args.command != Command::Check && text.ends_with('\n') {
                text.pop();
                if text.ends_with('\r') {
                    text.pop();
                }
            }
            text
        }
        Input::RequestJson => {
            let request: CompletionRequest<'static> = serde_json::from_str(&stdin()?)
                .map_err(|error| format!("invalid request: {error}"))?;
            return complete(&engine, &request);
        }
    };
    match args.command {
        Command::Complete => {
            let (source, selection) = args.place(source)?;
            let mut request = CompletionRequest::new(source, 0)
                .with_selection(selection)
                .with_encoding(args.encoding)
                .with_mode(args.mode)
                .with_trigger(args.trigger);
            if let Some(max) = args.max {
                request = request.with_max_candidates(max);
            }
            complete(&engine, &request)
        }
        Command::Analyze => {
            let (source, selection) = args.place(source)?;
            let request = AnalyzeRequest::new(source, selection.end as usize)
                .with_encoding(args.encoding)
                .with_mode(args.mode);
            analyze(&engine, &request)
        }
        Command::Check => {
            let request = CheckRequest::new(source)
                .with_encoding(args.encoding)
                .with_mode(args.mode);
            let result = engine.check(&request).map_err(|error| error.to_string())?;
            let valid = result.is_valid();
            let fields = [("valid", valid.to_string())];
            print(&versioned(&fields, Some(&json!(&result)?)))?;
            Ok(if valid { 0 } else { INVALID })
        }
    }
}

fn complete(engine: &Engine, request: &CompletionRequest<'_>) -> Result<u8, String> {
    let response = engine
        .complete(request)
        .map_err(|error| error.to_string())?;
    print(&versioned(&[], Some(&json!(&response)?)))?;
    Ok(0)
}

fn analyze(engine: &Engine, request: &AnalyzeRequest<'_>) -> Result<u8, String> {
    let analysis = engine.analyze(request).map_err(|error| error.to_string())?;
    let mode = match analysis.state.mode() {
        Mode::Math => "math",
        Mode::Text => "text",
    };
    let open: Vec<_> = analysis.state.open_constructs().collect();
    let fields = [
        ("diagnostics", json!(&analysis.diagnostics)?),
        ("partial", json!(&analysis.partial)?),
        ("mode", json!(&mode)?),
        ("open", json!(&open)?),
        ("closers", json!(&analysis.closers())?),
    ];
    print(&versioned(&fields, None))?;
    Ok(0)
}

/// An object that starts with `schemaVersion`, then has `fields`, whose values
/// are JSON, then the fields of `rest`, a pretty-printed object that is not
/// empty. The library's structs are written directly, not through
/// `serde_json::Value`, which would sort the fields and widen the scores.
fn versioned(fields: &[(&str, String)], rest: Option<&str>) -> String {
    let mut out = format!("{{\n  \"schemaVersion\": {SCHEMA_VERSION}");
    for (name, value) in fields {
        // A JSON string has no raw line break, so this only indents.
        let value = value.replace('\n', "\n  ");
        let _ = write!(out, ",\n  \"{name}\": {value}");
    }
    match rest.and_then(|object| object.strip_prefix('{')) {
        Some(members) => {
            out.push(',');
            out.push_str(members);
        }
        None => out.push_str("\n}"),
    }
    out.push('\n');
    out
}

/// All of stdin, without a byte order mark.
fn stdin() -> Result<String, String> {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|error| format!("cannot read stdin: {error}"))?;
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }
    Ok(text)
}

/// Writes to stdout. A reader that stops early is not an error.
fn print(text: &str) -> Result<(), String> {
    let mut out = io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
            Err(format!("cannot write: {error}"))
        }
        _ => Ok(()),
    }
}
