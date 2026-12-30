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

use lsp_server::{Connection, Message};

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
    let Ok((connection, reader, writer)) = stdio() else {
        report("the IO threads did not start");
        return ExitCode::FAILURE;
    };
    // `run` owns the connection and drops it, on return, on a panic, or with
    // the closure if the thread does not start: that ends the writer thread.
    let server = thread::Builder::new()
        .name("katex-lsp".into())
        .stack_size(STACK_BYTES)
        .spawn(move || katex_complete_lsp::run(connection));
    let exit = server.map(thread::JoinHandle::join);
    // The writer first, always: the process must not end in the middle of a
    // frame. lsp-server's `IoThreads::join` skips the writer when the reader
    // failed, so a malformed message could cut the last frame short.
    finish(writer);
    let Ok(Ok(exit)) = exit else {
        // Not joining the reader: it may block on stdin.
        report("the server thread failed");
        return ExitCode::FAILURE;
    };
    finish(reader);
    ExitCode::from(exit.code())
}

type IoThread = thread::JoinHandle<io::Result<()>>;

/// Joins an IO thread and reports how it failed.
fn finish(thread: IoThread) {
    match thread.join() {
        Ok(Ok(())) => {}
        // Only the kind: the text of the error may hold a message body.
        Ok(Err(error)) => report(&format!("io error: {:?}", error.kind())),
        Err(_) => report("an IO thread failed"),
    }
}

/// The server's end of a connection over stdin and stdout, with the reader
/// and writer threads that carry it.
///
/// The reader ends at the end of stdin, at `exit`, at a malformed message or
/// once the server is gone; dropping its sender ends the server loop. The
/// writer ends once the server has dropped every sender, after writing all
/// that was sent.
///
/// Both channels hold nothing, as in lsp-server's own stdio transport, so a
/// slow side holds the other back and messages do not pile up in memory.
/// `Connection::memory()` would queue without limit.
fn stdio() -> io::Result<(Connection, IoThread, IoThread)> {
    let (to_writer, receiver) = crossbeam_channel::bounded::<Message>(0);
    let (sender, from_reader) = crossbeam_channel::bounded::<Message>(0);
    let server = Connection {
        sender: to_writer,
        receiver: from_reader,
    };
    let writer = thread::Builder::new()
        .name("katex-lsp-writer".into())
        .spawn(move || {
            let mut stdout = io::stdout().lock();
            receiver
                .into_iter()
                .try_for_each(|message| message.write(&mut stdout))
        })?;
    let reader = thread::Builder::new()
        .name("katex-lsp-reader".into())
        .spawn(move || {
            let mut stdin = io::stdin().lock();
            while let Some(message) = Message::read(&mut stdin)? {
                let exit = matches!(&message, Message::Notification(n) if n.method == "exit");
                if sender.send(message).is_err() || exit {
                    break;
                }
            }
            Ok(())
        })?;
    Ok((server, reader, writer))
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
