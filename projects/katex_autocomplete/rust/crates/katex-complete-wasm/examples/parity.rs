//! The native side of `scripts/wasm-parity.mjs` (`npm run wasm:parity`), which
//! asks the same of the built `.wasm` and requires equal strings.
//!
//! Each line of standard input is
//! `{"options": "<engine options JSON>", "call": "...", "request": "<JSON>"}`;
//! the call is `complete`, `analyze` or `check`. Each gives one line of
//! standard output: `ok <response JSON>`, or `err <error JSON>` with the text
//! that the `.wasm` throws. Both sides go through [`katex_complete_wasm::api`].

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::error::Error;
use std::io::{self, BufRead, Write};

use katex_complete::Engine;
use katex_complete_wasm::api::{self, ErrorBody};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    options: String,
    call: Call,
    request: String,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Call {
    Complete,
    Analyze,
    Check,
}

/// One engine for each distinct options text.
type Engines = HashMap<String, Result<Engine, ErrorBody>>;

fn answer(engines: &mut Engines, line: Line) -> Result<String, ErrorBody> {
    let engine = match engines.entry(line.options) {
        Entry::Occupied(entry) => entry.into_mut(),
        Entry::Vacant(entry) => {
            let built = api::engine(entry.key());
            entry.insert(built)
        }
    };
    let engine = engine.as_ref().map_err(Clone::clone)?;
    let call = match line.call {
        Call::Complete => api::complete,
        Call::Analyze => api::analyze,
        Call::Check => api::check,
    };
    call(engine, &line.request)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut engines = Engines::new();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        match answer(&mut engines, serde_json::from_str(&line?)?) {
            Ok(response) => writeln!(out, "ok {response}")?,
            Err(error) => writeln!(out, "err {}", serde_json::to_string(&error)?)?,
        }
    }
    out.flush()?;
    Ok(())
}
