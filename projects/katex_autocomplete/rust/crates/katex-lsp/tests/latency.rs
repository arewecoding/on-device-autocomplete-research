//! The budgets of design section 12, printed and not gated. Run with
//! `cargo test --release -p katex-complete-lsp --test latency -- --ignored --nocapture`.
//!
//! Each figure is taken twice: in process (the handling alone) and over the
//! built binary's stdio, which adds framing, JSON and the pipes.

use std::fmt::Write as _;
use std::io::BufReader;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use lsp_server::{Connection, Message, Notification, Request, RequestId};
use serde_json::{Value, json};

const URI: &str = "file:///c%3A/notes/latency";
const TIMEOUT: Duration = Duration::from_secs(60);

/// How a figure is measured, and how to start such a server.
type How = (&'static str, fn() -> Link);

enum Link {
    Memory(Connection),
    Stdio(Child, ChildStdin, Receiver<Message>),
}

impl Link {
    fn memory() -> Self {
        let (server, client) = Connection::memory();
        thread::spawn(move || katex_complete_lsp::run(server));
        Self::Memory(client)
    }

    fn stdio() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_katex-lsp"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the binary starts");
        let stdin = child.stdin.take().expect("piped");
        let mut stdout = BufReader::new(child.stdout.take().expect("piped"));
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            while let Ok(Some(message)) = Message::read(&mut stdout) {
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        Self::Stdio(child, stdin, receiver)
    }

    fn send(&mut self, message: Message) {
        match self {
            Self::Memory(client) => client.sender.send(message).expect("the server reads"),
            Self::Stdio(_, stdin, _) => message.write(stdin).expect("the server reads"),
        }
    }

    fn receive(&self) -> Message {
        match self {
            Self::Memory(client) => client.receiver.recv_timeout(TIMEOUT).expect("a message"),
            Self::Stdio(_, _, receiver) => receiver.recv_timeout(TIMEOUT).expect("a message"),
        }
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(Notification::new(method.to_owned(), params).into());
    }

    /// Sends a request and returns its result, skipping notifications.
    fn request(&mut self, id: i32, method: &str, params: Value) -> Value {
        self.send(Request::new(RequestId::from(id), method.to_owned(), params).into());
        loop {
            if let Message::Response(response) = self.receive() {
                return response.response_result.expect("a result");
            }
        }
    }

    fn publication(&self) -> Value {
        loop {
            match self.receive() {
                Message::Notification(note) if note.method.ends_with("publishDiagnostics") => {
                    return note.params;
                }
                _ => {}
            }
        }
    }

    fn start(mut self, diagnostics: bool) -> Self {
        let options = json!({"diagnostics": {"delay": 0, "enable": diagnostics}});
        let capabilities = json!({"general": {"positionEncodings": ["utf-16"]},
            "textDocument": {"completion": {"completionItem": {"snippetSupport": true}}}});
        self.request(
            0,
            "initialize",
            json!({"capabilities": capabilities, "initializationOptions": options}),
        );
        self.notify("initialized", json!({}));
        self
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        if let Self::Stdio(child, ..) = self {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn open(uri: &str, language: &str, text: &str) -> Message {
    let item = json!({"uri": uri, "languageId": language, "version": 1, "text": text});
    Notification::new(
        "textDocument/didOpen".to_owned(),
        json!({"textDocument": item}),
    )
    .into()
}

fn change(version: usize, text: &str) -> Message {
    Notification::new(
        "textDocument/didChange".to_owned(),
        json!({"textDocument": {"uri": URI, "version": version},
            "contentChanges": [{"text": text}]}),
    )
    .into()
}

/// About `bytes` of notes: prose with inline and display formulas, each
/// formula different, so that a cold pass checks every one.
fn markdown(bytes: usize) -> String {
    let mut text = String::new();
    let mut n = 0;
    while text.len() < bytes {
        n += 1;
        let _ = write!(
            text,
            "## Section {n}\n\nSome prose about the value $x_{{{n}}}^2 + \\alpha$ and its \
             bound, followed by `code` and more words to read.\n\n$$\n\
             \\sum_{{k=1}}^{{{n}}} \\frac{{1}}{{k^2}} \\le \\frac{{\\pi^2}}{{6}}\n$$\n\n"
        );
    }
    text
}

/// The text of the `i`-th edit: the last formula, and only it, is new. The
/// returned line is that of the cursor, after `\al`.
fn edited(base: &str, i: usize) -> (String, usize) {
    let line = base.matches('\n').count();
    (format!("{base}$y_{{{i}}} + \\al$\n"), line)
}

fn report(name: &str, mut times: Vec<Duration>, budget: u32) {
    times.sort_unstable();
    let at = |percent: usize| {
        let rank = (times.len() * percent).div_ceil(100).max(1);
        times[rank - 1].as_secs_f64() * 1000.0
    };
    let verdict = if at(99) < f64::from(budget) {
        "within"
    } else {
        "OVER"
    };
    println!(
        "{name}: p50 {:.3} ms, p99 {:.3} ms, {} samples; budget {budget} ms: {verdict}",
        at(50),
        at(99),
        times.len()
    );
}

/// `didChange` and a completion, with no diagnostics pass; then the same
/// completion again, to tell how much of it the change costs.
fn completion(link: Link, name: &str, bytes: usize, samples: usize, budget: u32) {
    let base = markdown(bytes);
    let mut link = link.start(false);
    link.send(open(URI, "markdown", &base));
    link.publication();
    let mut times = Vec::with_capacity(samples);
    let mut alone = Vec::with_capacity(samples);
    for i in 0..samples {
        let (new_text, row) = edited(&base, i);
        // `$y_{i} + \al`
        let character = format!("$y_{{{i}}} + \\al").len();
        let message = change(i + 2, &new_text);
        let params = json!({"textDocument": {"uri": URI},
            "position": {"line": row, "character": character}});
        let id = 2 * i32::try_from(i).expect("few samples") + 1;
        let start = Instant::now();
        link.send(message);
        let result = link.request(id, "textDocument/completion", params.clone());
        times.push(start.elapsed());
        assert_eq!(result["items"][0]["label"], "\\alpha", "{result}");
        let start = Instant::now();
        link.request(id + 1, "textDocument/completion", params);
        alone.push(start.elapsed());
    }
    report(name, times, budget);
    report(&format!("  completion alone, {name}"), alone, budget);
}

/// From `didChange` to its diagnostics, with every other formula cached.
fn warm_pass(link: Link, name: &str, bytes: usize, samples: usize, budget: u32) {
    let base = markdown(bytes);
    let mut link = link.start(true);
    link.send(open(URI, "markdown", &base));
    link.publication();
    let mut times = Vec::with_capacity(samples);
    for i in 0..samples {
        let message = change(i + 2, &edited(&base, i).0);
        let start = Instant::now();
        link.send(message);
        let published = link.publication();
        times.push(start.elapsed());
        assert_eq!(published["version"], i + 2);
    }
    report(name, times, budget);
}

/// 200 `\newcommand`s and 400 formulas, each in a new server: from `didOpen` to
/// the diagnostics.
fn cold_latex(make: fn() -> Link, name: &str, samples: usize, budget: u32) {
    let letters = |mut n: usize| {
        let mut name = String::new();
        for _ in 0..3 {
            name.push(char::from(b'a' + u8::try_from(n % 26).expect("a letter")));
            n /= 26;
        }
        name
    };
    let mut text = String::new();
    for n in 0..200 {
        let _ = writeln!(
            text,
            "\\newcommand{{\\m{}}}[1]{{\\mathbf{{#1}}_{{{n}}}}}",
            letters(n)
        );
    }
    for n in 0..400 {
        let _ = writeln!(
            text,
            "Text $\\m{}{{x}} + \\frac{{{n}}}{{2}}$ here.\n",
            letters(n % 200)
        );
    }
    let mut times = Vec::with_capacity(samples);
    for _ in 0..samples {
        let mut link = make().start(true);
        let message = open(URI, "latex", &text);
        let start = Instant::now();
        link.send(message);
        let published = link.publication();
        times.push(start.elapsed());
        assert_eq!(published["diagnostics"], json!([]));
    }
    report(name, times, budget);
}

#[test]
#[ignore = "prints latency figures; run in release"]
fn budgets() {
    if cfg!(debug_assertions) {
        println!("WARNING: a debug build; the budgets are for release");
    }
    // A debug build is some 30 times slower, and its figures gate nothing.
    let fewer = if cfg!(debug_assertions) { 10 } else { 1 };
    let links: [How; 2] = [("in process", Link::memory), ("stdio", Link::stdio)];
    for (how, make) in links {
        let name = |what: &str| format!("{what} ({how})");
        completion(
            make(),
            &name("change+completion, 100 KB"),
            100 << 10,
            300 / fewer,
            3,
        );
        completion(
            make(),
            &name("change+completion, 1 MB"),
            1 << 20,
            100 / fewer,
            20,
        );
        warm_pass(
            make(),
            &name("change+warm pass, 100 KB"),
            100 << 10,
            300 / fewer,
            5,
        );
        cold_latex(make, &name("cold LaTeX pass"), 50 / fewer, 50);
    }
}
