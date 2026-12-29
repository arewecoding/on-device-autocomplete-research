//! The KaTeX language server: completion and diagnostics for the math in
//! Markdown and LaTeX documents. The design is `docs/rust-lsp-design.md`.
//!
//! The library exists for the binary and the tests; it is not a public API.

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
// The modules are stubs until the server loop and the handlers use them.
// Remove this once completion and diagnostics are wired in.
#![allow(dead_code)]

mod capabilities;
mod completion;
mod config;
mod diagnostics;
mod document;
mod log;
mod macros;
mod messages;
mod position;
mod protocol;
mod regions;
mod server;
mod validate;

use lsp_server::Connection;

#[doc(hidden)]
pub use config::KNOWN_KEYS;
#[doc(hidden)]
pub use log::install_panic_hook;

/// How the server loop ended.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// `exit` after `shutdown`.
    Shutdown,
    /// `exit` without `shutdown`.
    NoShutdown,
    /// The client's end closed without `exit`.
    Eof,
}

impl Exit {
    /// The process exit code.
    #[must_use]
    pub fn code(self) -> u8 {
        match self {
            Self::Shutdown => 0,
            Self::NoShutdown | Self::Eof => 1,
        }
    }
}

/// Serves one client until `exit` or the end of its messages.
#[doc(hidden)]
#[must_use]
pub fn run(connection: Connection) -> Exit {
    server::serve(connection)
}
