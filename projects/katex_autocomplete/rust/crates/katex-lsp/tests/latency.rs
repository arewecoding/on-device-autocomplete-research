//! The budgets of design section 12, printed and not gated. Run with
//! `cargo test --release -p katex-complete-lsp --test latency -- --ignored --nocapture`.
//!
//! Each figure is taken twice: in process (the handling alone) and over the
//! built binary's stdio, which adds framing, JSON and the pipes. A change is
//! sent as a range, as a client of incremental sync does, or as the whole
//! text.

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

fn change(version: usize, content: &Value) -> Message {
    Notification::new(
        "textDocument/didChange".to_owned(),
        json!({"textDocument": {"uri": URI, "version": version},
            "contentChanges": [content]}),
    )
    .into()
}

/// Where the edits are typed, and how they are sent.
#[derive(Clone, Copy)]
enum Typing {
    /// At the end of the document.
    End,
    /// The same, each change being the whole text.
    Whole,
    /// Between two sections in the middle.
    Middle,
    /// On the first line, with no blank line before it.
    First,
    /// In the middle, an opener that pairs anew every `$$` after it.
    Unclosed,
}

/// The document that is edited: the edited line goes between the two halves,
/// which are apart from it by blank lines.
struct Edited {
    typing: Typing,
    head: String,
    tail: String,
}

impl Edited {
    fn new(bytes: usize, typing: Typing) -> Self {
        let mut head = markdown(bytes);
        let at = match typing {
            Typing::End | Typing::Whole => head.len(),
            Typing::First => 0,
            Typing::Middle | Typing::Unclosed => {
                head[..bytes / 2].rfind("## Section").expect("a section")
            }
        };
        let tail = head.split_off(at);
        Self { typing, head, tail }
    }

    /// The text before any edit.
    fn base(&self) -> String {
        format!("{}\n\n{}", self.head, self.tail)
    }

    /// The `i`-th edit: the line, and only it, is new. Also returns the
    /// position of a cursor after its `\al`.
    fn edit(&self, i: usize) -> (Value, Value) {
        let row = self.head.matches('\n').count();
        let opener = match self.typing {
            Typing::Unclosed => "$$",
            _ => "$",
        };
        let typed = format!("{opener}y_{{{i}}} + \\al");
        let line = match self.typing {
            Typing::Unclosed => typed.clone(),
            _ => format!("{typed}$"),
        };
        let content = if matches!(self.typing, Typing::Whole) {
            json!({"text": format!("{}{line}\n\n{}", self.head, self.tail)})
        } else {
            let at = json!({"line": row, "character": 0});
            let end = json!({"line": row, "character": 99});
            json!({"range": {"start": at, "end": end}, "text": line})
        };
        (content, json!({"line": row, "character": typed.len()}))
    }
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
fn completion(link: Link, name: &str, document: &Edited, samples: usize, budget: u32) {
    let mut link = link.start(false);
    link.send(open(URI, "markdown", &document.base()));
    link.publication();
    let mut times = Vec::with_capacity(samples);
    let mut alone = Vec::with_capacity(samples);
    for i in 0..samples {
        let (content, position) = document.edit(i);
        let message = change(i + 2, &content);
        let params = json!({"textDocument": {"uri": URI}, "position": position});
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
fn warm_pass(link: Link, name: &str, document: &Edited, samples: usize, budget: u32) {
    let mut link = link.start(true);
    link.send(open(URI, "markdown", &document.base()));
    link.publication();
    let mut times = Vec::with_capacity(samples);
    for i in 0..samples {
        let message = change(i + 2, &document.edit(i).0);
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
        for (typing, typed) in [
            (Typing::End, "at the end"),
            (Typing::Whole, "at the end, whole text"),
            (Typing::Middle, "in the middle"),
            (Typing::First, "on the first line"),
            (Typing::Unclosed, "unclosed $$ in the middle"),
        ] {
            for (size, bytes, samples, budget) in
                [("100 KB", 100 << 10, 300, 3), ("1 MB", 1 << 20, 100, 20)]
            {
                completion(
                    make(),
                    &name(&format!("change+completion, {size}, {typed}")),
                    &Edited::new(bytes, typing),
                    samples / fewer,
                    budget,
                );
            }
            warm_pass(
                make(),
                &name(&format!("change+warm pass, 100 KB, {typed}")),
                &Edited::new(100 << 10, typing),
                300 / fewer,
                5,
            );
        }
        cold_latex(make, &name("cold LaTeX pass"), 50 / fewer, 50);
    }
}
