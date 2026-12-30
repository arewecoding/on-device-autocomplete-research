//! `katex-lsp`: the language server on stdio (`docs/rust-lsp-design.md`).

#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::print_stdout,
        clippy::dbg_macro
    )
)]

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;
use std::thread;

use lsp_server::Connection;

/// The stack of the loop thread; the Windows main thread has only 1 MiB.
const STACK_BYTES: usize = 8 << 20;

const HELP: &str = "katex-lsp: language server for KaTeX math in Markdown and LaTeX

Usage: katex-lsp [--stdio]

Options:
  --stdio    accepted and ignored: stdio is the only transport
  --version  print the version
  --help     print this help";

/// What the arguments ask for.
#[derive(Debug, PartialEq, Eq)]
enum Action {
    Serve,
    Version,
    Help,
    Unknown,
}

/// An unknown argument wins over `--help`, which wins over `--version`.
fn parse(args: impl IntoIterator<Item = OsString>) -> Action {
    let (mut help, mut version) = (false, false);
    for arg in args {
        match arg.to_str() {
            Some("--stdio") => {}
            Some("--help") => help = true,
            Some("--version") => version = true,
            _ => return Action::Unknown,
        }
    }
    if help {
        Action::Help
    } else if version {
        Action::Version
    } else {
        Action::Serve
    }
}

fn main() -> ExitCode {
    match parse(std::env::args_os().skip(1)) {
        Action::Serve => serve(),
        Action::Version => print(concat!("katex-lsp ", env!("CARGO_PKG_VERSION"))),
        Action::Help => print(HELP),
        Action::Unknown => {
            report("unknown argument (see --help)");
            ExitCode::from(2)
        }
    }
}

fn print(text: &str) -> ExitCode {
    match writeln!(io::stdout(), "{text}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// A line on stderr. Never document text.
fn report(message: &str) {
    // Nothing is left to do if stderr is closed too.
    let _ = writeln!(io::stderr().lock(), "katex-lsp: {message}");
}

fn serve() -> ExitCode {
    katex_complete_lsp::install_panic_hook();
    let (connection, io_threads) = Connection::stdio();
    // `run` owns the connection and drops it, which ends the writer thread.
    let server = thread::Builder::new()
        .name("katex-lsp".into())
        .stack_size(STACK_BYTES)
        .spawn(move || katex_complete_lsp::run(connection));
    let Ok(Ok(exit)) = server.map(thread::JoinHandle::join) else {
        // Not joining the IO threads: the reader may block on stdin.
        report("the server thread failed");
        return ExitCode::FAILURE;
    };
    if let Err(error) = io_threads.join() {
        // Only the kind: the text of the error may hold a message body.
        report(&format!("io error: {:?}", error.kind()));
    }
    ExitCode::from(exit.code())
}

#[cfg(test)]
mod tests {
    use super::{Action, parse};

    fn action(args: &[&str]) -> Action {
        parse(args.iter().map(Into::into))
    }

    #[test]
    fn arguments() {
        assert_eq!(action(&[]), Action::Serve);
        assert_eq!(action(&["--stdio"]), Action::Serve);
        assert_eq!(action(&["--version"]), Action::Version);
        assert_eq!(action(&["--stdio", "--help"]), Action::Help);
        assert_eq!(action(&["--port"]), Action::Unknown);
        assert_eq!(action(&["--help", "x"]), Action::Unknown);
    }
}
