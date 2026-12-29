//! Markdown regions (design 7.1): a port of the extraction of
//! `rust/oracle/notes.mjs` with byte offsets. Quote markers are masked rather
//! than stripped out, openers without a closer become open regions, and math
//! fences are display math.
//!
//! The document is cut into segments that formulas cannot cross. A segment's
//! lines, without their quote prefixes, are joined into one text, scanned, and
//! the offsets mapped back. Every search goes through an [`Index`] built once
//! per text, so the scan stays linear (up to a logarithm).

use std::collections::HashMap;
use std::ops::Range;

use katex_complete::MathMode;

use super::{OpenRegion, Region, RegionSettings, Regions};

/// The regions of a Markdown document.
pub(super) fn extract(text: &str, settings: &RegionSettings) -> Regions {
    let mut lines = lines(text).peekable();
    skip_front_matter(text, &mut lines);
    let mut walk = Walk {
        text,
        settings,
        regions: Regions::default(),
        segment: Segment::default(),
        depth: 0,
        fence: None,
        display: None,
    };
    for line in lines {
        walk.line(line);
    }
    walk.finish();
    walk.regions
}

// ------------------------------------------------------------------- Lines

/// One line, as document bytes.
#[derive(Clone, Copy, Debug)]
struct Line {
    /// The first byte of the line.
    start: usize,
    /// The first byte after the quote prefix.
    content: usize,
    /// The line end, or the document end.
    end: usize,
    /// The first byte of the next line.
    next: usize,
}

/// The lines of `text`, ended by `\n`, `\r\n` or `\r`. A text that ends with a
/// line end has an empty last line.
fn lines(text: &str) -> impl Iterator<Item = Line> + '_ {
    let mut from = Some(0);
    std::iter::from_fn(move || {
        let start = from?;
        let rest = text.get(start..)?;
        let (end, next) = if let Some(at) = rest.find(['\n', '\r']) {
            let end = start + at;
            let pair = rest.get(at..).is_some_and(|rest| rest.starts_with("\r\n"));
            let next = end + if pair { 2 } else { 1 };
            from = Some(next);
            (end, next)
        } else {
            from = None;
            (text.len(), text.len())
        };
        Some(Line {
            start,
            content: start,
            end,
            next,
        })
    })
}

fn slice(text: &str, range: Range<usize>) -> &str {
    text.get(range).unwrap_or_default()
}

/// Skips a `---` block at line 0, if it has a closing line.
fn skip_front_matter<I: Iterator<Item = Line>>(text: &str, lines: &mut std::iter::Peekable<I>) {
    let trimmed = |line: &Line| slice(text, line.start..line.end).trim_end_matches([' ', '\t']);
    let Some(first) = lines.peek() else { return };
    if trimmed(first) != "---" {
        return;
    }
    let close = self::lines(text)
        .skip(1)
        .find(|line| matches!(trimmed(line), "---" | "..."));
    if let Some(close) = close {
        while lines.next_if(|line| line.start <= close.start).is_some() {}
    }
}

// ----------------------------------------------------------- Prefixes, fences

/// The number of bytes of `[ \t]` at the start of `bytes`.
fn blanks(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .take_while(|&&byte| byte == b' ' || byte == b'\t')
        .count()
}

/// The length of the indentation and the list markers that may stand before a
/// fence or a quote marker.
fn list_prefix(bytes: &[u8]) -> usize {
    let mut at = blanks(bytes);
    loop {
        let rest = bytes.get(at..).unwrap_or_default();
        let marker = if let Some(b'-' | b'*' | b'+') = rest.first() {
            1
        } else {
            let digits = rest
                .iter()
                .take(10)
                .take_while(|byte| byte.is_ascii_digit())
                .count();
            match rest.get(digits) {
                Some(b'.' | b')') if (1..=9).contains(&digits) => digits + 1,
                _ => return at,
            }
        };
        let space = blanks(rest.get(marker..).unwrap_or_default());
        if space == 0 {
            return at;
        }
        at += marker + space;
    }
}

/// Takes up to `most` quote markers `>[ \t]?` from `bytes[from..]`: the end of
/// the last one and how many were taken. `indented` allows `[ \t]*` before
/// each.
fn markers(bytes: &[u8], from: usize, most: usize, indented: bool) -> (usize, usize) {
    let (mut at, mut taken) = (from, 0);
    while taken < most {
        let rest = bytes.get(at..).unwrap_or_default();
        let indent = if indented { blanks(rest) } else { 0 };
        if rest.get(indent) != Some(&b'>') {
            break;
        }
        at += indent + 1;
        if matches!(bytes.get(at), Some(b' ' | b'\t')) {
            at += 1;
        }
        taken += 1;
    }
    (at, taken)
}

/// The length of the quote prefix of `line` with at most `most` markers, and
/// its number of markers. Both are 0 for a line that is not quoted.
fn quote_prefix(line: &str, most: usize) -> (usize, usize) {
    let bytes = line.as_bytes();
    match markers(bytes, list_prefix(bytes), most, false) {
        (_, 0) => (0, 0),
        found => found,
    }
}

/// A fence opener: its character, its length and its info string.
fn fence_opener(line: &str) -> Option<(u8, usize, &str)> {
    let rest = line.get(list_prefix(line.as_bytes())..)?;
    let marker = *rest.as_bytes().first()?;
    if marker != b'`' && marker != b'~' {
        return None;
    }
    let length = rest.bytes().take_while(|&byte| byte == marker).count();
    let info = rest.get(length..)?;
    (length >= 3 && (marker == b'~' || !info.contains('`'))).then_some((marker, length, info))
}

fn closes_fence(line: &str, marker: u8, length: usize) -> bool {
    let run = line.trim_matches([' ', '\t']);
    run.len() >= length && run.bytes().all(|byte| byte == marker)
}

/// An open fenced block.
struct Fence {
    marker: u8,
    length: usize,
    /// The quote depth it opened at.
    depth: usize,
    /// The body of a math fence; `None` for any other fence.
    math: Option<Body>,
}

/// The body lines of a math fence.
struct Body {
    lines: Vec<Line>,
    /// The end of the opener's line.
    opener_end: usize,
}

/// The quote prefixes of `lines` that lie inside `start..end`. `lines` are in
/// order.
fn masks(lines: &[Line], start: usize, end: usize) -> Vec<Range<usize>> {
    let from = lines.partition_point(|line| line.content <= start);
    lines
        .get(from..)
        .unwrap_or_default()
        .iter()
        .take_while(|line| line.start < end)
        .filter_map(|line| {
            let range = line.start.max(start)..line.content.min(end);
            (!range.is_empty()).then_some(range)
        })
        .collect()
}

impl Body {
    fn start(&self, otherwise: usize) -> usize {
        self.lines.first().map_or(otherwise, |line| line.content)
    }

    /// The closed region, up to the closing line at `end`.
    fn close(&self, end: usize, regions: &mut Regions) {
        let start = self.start(end);
        regions.closed.push(Region {
            start,
            end,
            mode: MathMode::Display,
            check: true,
            masked: masks(&self.lines, start, end),
        });
    }

    /// The open region of a fence that its quote or the document ended.
    fn abandon(&self, limit: usize, regions: &mut Regions) {
        let start = self.start(limit);
        regions.open.push(OpenRegion {
            start,
            limit,
            mode: MathMode::Display,
            masked: masks(&self.lines, start, limit),
        });
    }

    /// Where the body ends when its quote does.
    fn last_end(&self) -> usize {
        self.lines.last().map_or(self.opener_end, |line| line.end)
    }
}

// ---------------------------------------------------------------- Segments

/// Where `line` starts and ends without its surrounding whitespace. Computed
/// once per line: trimming at every opener would be quadratic.
fn inner(line: &str) -> Range<usize> {
    line.len() - line.trim_start().len()..line.trim_end().len()
}

/// Whether a two-byte opener at `at` starts or ends the line of `inner`.
fn opens_or_ends(inner: &Range<usize>, at: usize) -> bool {
    at <= inner.start || at + 2 >= inner.end
}

/// The display formula open after a line. One `holds` if its opener starts or
/// ends its line: only then is a later `>` math.
#[derive(Clone, Copy)]
struct Guess {
    kind: Kind,
    holds: bool,
}

/// The display formula open after `line`, given the one open before it.
fn display_after(line: &str, open: Option<Guess>, brackets: bool) -> Option<Guess> {
    // Without these bytes nothing opens, or the open formula cannot close.
    // Checked first so that most lines need no index.
    let possible = match open.map(|guess| guess.kind) {
        None => line.contains("$$") || line.contains("\\["),
        Some(Kind::Bracket) => line.contains("\\]"),
        Some(_) => line.contains("$$"),
    };
    if !possible {
        return open;
    }
    let mut from = 0;
    if let Some(guess) = open {
        let index = Index::new(line);
        match index.closer(guess.kind, 0, line.len()) {
            Some(at) => from = at + 2,
            None => return open,
        }
    }
    let rest = line.get(from..)?;
    let mut next: Option<Guess> = None;
    let inner = inner(rest);
    for found in scan(rest, &Index::new(rest), &[], brackets) {
        if found.close.is_some() || !found.kind.is_display() {
            continue;
        }
        // After a closer, `rest` does not start its line.
        let holds = if from == 0 {
            opens_or_ends(&inner, found.at)
        } else {
            found.at + 2 >= inner.end
        };
        if next.is_none_or(|next| holds && !next.holds) {
            next = Some(Guess {
                kind: found.kind,
                holds,
            });
        }
    }
    next
}

/// The walk over the lines of a document.
struct Walk<'a> {
    text: &'a str,
    settings: &'a RegionSettings,
    regions: Regions,
    segment: Segment,
    /// The quote depth of the segment.
    depth: usize,
    fence: Option<Fence>,
    display: Option<Guess>,
}

impl Walk<'_> {
    fn line(&mut self, mut line: Line) {
        let raw = slice(self.text, line.start..line.end);
        if let Some(fence) = &mut self.fence {
            let (prefix, quoted) = quote_prefix(raw, fence.depth);
            if quoted == fence.depth {
                line.content = line.start + prefix;
                let rest = raw.get(prefix..).unwrap_or_default();
                if closes_fence(rest, fence.marker, fence.length) {
                    if let Some(body) = &fence.math {
                        body.close(line.start, &mut self.regions);
                    }
                    self.fence = None;
                } else if let Some(body) = &mut fence.math {
                    body.lines.push(line);
                }
                return;
            }
            // The quote of the fence ended, and the fence with it.
            if let Some(body) = &fence.math {
                body.abandon(body.last_end(), &mut self.regions);
            }
            self.fence = None;
        }

        let (prefix, quoted) = match self.display {
            Some(Guess { holds: true, .. }) => markers(raw.as_bytes(), 0, self.depth, true),
            _ => quote_prefix(raw, usize::MAX),
        };
        line.content = line.start + prefix;
        let content = raw.get(prefix..).unwrap_or_default();
        if quoted != self.depth {
            self.flush();
            self.depth = quoted;
        }
        if let Some((marker, length, info)) = fence_opener(content) {
            self.flush();
            let math = info
                .split_whitespace()
                .next()
                .is_some_and(|word| self.settings.math_fences.iter().any(|fence| fence == word));
            self.fence = Some(Fence {
                marker,
                length,
                depth: quoted,
                math: math.then(|| Body {
                    lines: Vec::new(),
                    opener_end: line.end,
                }),
            });
            return;
        }
        self.segment.push(self.text, line);
        // A blank line ends the guess, so that a stray `$$` hides no quote.
        self.display = if content.trim().is_empty() {
            None
        } else {
            display_after(content, self.display, self.settings.brackets)
        };
    }

    /// Scans the segment and starts a new one.
    fn flush(&mut self) {
        self.segment
            .regions(self.settings.brackets, &mut self.regions);
        self.segment = Segment::default();
        self.display = None;
    }

    fn finish(&mut self) {
        self.flush();
        if let Some(body) = self.fence.take().and_then(|fence| fence.math) {
            body.abandon(self.text.len(), &mut self.regions);
        }
    }
}

/// Lines that formulas cannot leave.
#[derive(Default)]
struct Segment {
    /// The contents of the lines, with the line ends between them.
    text: String,
    lines: Vec<Line>,
    /// Where each line starts in `text`.
    starts: Vec<usize>,
    /// The [`inner`] part of each line, in `text`.
    inners: Vec<Range<usize>>,
    /// Where the paragraphs that a blank line ends stop, in `text`.
    breaks: Vec<usize>,
    /// The end of the last line's content, in `text`.
    last_end: usize,
}

impl Segment {
    fn push(&mut self, document: &str, line: Line) {
        let content = slice(document, line.content..line.end);
        if let Some(previous) = self.lines.last() {
            // A blank line with no line end does not end a paragraph.
            let blank = content.bytes().all(|byte| byte == b' ' || byte == b'\t');
            if blank && line.next > line.end {
                self.breaks.push(self.last_end);
            }
            self.text
                .push_str(slice(document, previous.end..previous.next));
        }
        let start = self.text.len();
        let inner = inner(content);
        self.starts.push(start);
        self.inners.push(start + inner.start..start + inner.end);
        self.text.push_str(content);
        self.last_end = self.text.len();
        self.lines.push(line);
    }

    /// The line that holds the byte `at` of `text`.
    fn line_of(&self, at: usize) -> usize {
        self.starts
            .partition_point(|&start| start <= at)
            .saturating_sub(1)
    }

    /// The document byte of the byte `at` of `text`.
    fn to_document(&self, at: usize) -> usize {
        let line = self.line_of(at);
        match (self.lines.get(line), self.starts.get(line)) {
            (Some(line), Some(start)) => line.content + (at - start),
            _ => 0,
        }
    }

    /// Whether only spaces stand before or after the two-byte opener at `at`
    /// in its line.
    fn holds(&self, at: usize) -> bool {
        self.inners
            .get(self.line_of(at))
            .is_some_and(|inner| opens_or_ends(inner, at))
    }

    fn regions(&self, brackets: bool, regions: &mut Regions) {
        if self.lines.is_empty() {
            return;
        }
        let index = Index::new(&self.text);
        let found = scan(&self.text, &index, &self.breaks, brackets);
        // An unfinished `$$` or `\[` may have re-paired every later pair.
        let unfinished = found
            .iter()
            .any(|found| found.close.is_none() && found.kind.is_display());
        for (number, opener) in found.iter().enumerate() {
            let kind = opener.kind;
            let at = opener.at + kind.opener_length();
            let start = self.to_document(at);
            let mode = if kind.is_display() {
                MathMode::Display
            } else {
                MathMode::Inline
            };
            if let Some(close) = opener.close {
                let end = self.to_document(close);
                let nested = kind == Kind::Bracket && index.has_bracket_opener(at, close);
                regions.closed.push(Region {
                    start,
                    end,
                    mode,
                    check: !(kind.is_display() && unfinished || nested),
                    masked: masks(&self.lines, start, end),
                });
            } else {
                let mut limit = if kind.is_display() && self.holds(opener.at) {
                    self.text.len()
                } else {
                    paragraph_end(&self.breaks, opener.at, self.text.len())
                };
                if let Some(next) = found.get(number + 1) {
                    limit = limit.min(next.at);
                }
                let limit = self.to_document(limit);
                regions.open.push(OpenRegion {
                    start,
                    limit,
                    mode,
                    masked: masks(&self.lines, start, limit),
                });
            }
        }
    }
}

// ----------------------------------------------------------------- Formulas

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// `$`
    Dollar,
    /// `$$`
    Dollars,
    /// `\(`
    Paren,
    /// `\[`
    Bracket,
}

impl Kind {
    fn is_display(self) -> bool {
        matches!(self, Self::Dollars | Self::Bracket)
    }

    fn opener_length(self) -> usize {
        if self == Self::Dollar { 1 } else { 2 }
    }
}

/// A qualifying opener and its accepted closer.
struct Found {
    /// The opener's byte.
    at: usize,
    kind: Kind,
    /// The closer's byte.
    close: Option<usize>,
}

/// Where the paragraph that holds `at` ends.
fn paragraph_end(breaks: &[usize], at: usize, length: usize) -> usize {
    let next = breaks.partition_point(|&end| end < at);
    breaks.get(next).copied().unwrap_or(length)
}

/// The formulas of `text`, in order.
fn scan(text: &str, index: &Index, breaks: &[usize], brackets: bool) -> Vec<Found> {
    let bytes = text.as_bytes();
    let end_of = |at| paragraph_end(breaks, at, bytes.len());
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let next = bytes.get(at + 1).copied();
        let kind = match (byte, next) {
            (b'\\', Some(b'(')) if brackets => Kind::Paren,
            (b'\\', Some(b'[')) if brackets => Kind::Bracket,
            (b'\\', _) => {
                at += 2;
                continue;
            }
            (b'`', _) => {
                let ticks = bytes
                    .get(at..)
                    .unwrap_or_default()
                    .iter()
                    .take_while(|&&byte| byte == b'`')
                    .count();
                let close = index
                    .backticks(ticks, at + ticks)
                    .filter(|&close| close < end_of(at));
                at = close.unwrap_or(at) + ticks;
                continue;
            }
            (b'$', Some(b'$')) => Kind::Dollars,
            (b'$', _) => {
                let after = text.get(at + 1..).and_then(|rest| rest.chars().next());
                if after.is_none_or(char::is_whitespace) {
                    at += 1;
                    continue;
                }
                Kind::Dollar
            }
            _ => {
                at += 1;
                continue;
            }
        };
        let limit = if kind.is_display() {
            bytes.len()
        } else {
            end_of(at)
        };
        let length = kind.opener_length();
        let mut close = index.closer(kind, at + length, limit);
        if kind == Kind::Dollar {
            // The first `$` found has to qualify, or the opener is a dollar.
            close = close.filter(|&close| {
                let before = slice(text, 0..close).chars().next_back();
                !before.is_some_and(char::is_whitespace)
                    && !bytes.get(close + 1).is_some_and(u8::is_ascii_digit)
            });
        }
        found.push(Found { at, kind, close });
        // A closer is as long as its opener.
        at = close.unwrap_or(at) + length;
    }
    found
}

/// The positions of one closer, searchable by brace depth.
#[derive(Default)]
struct Closers {
    at: Vec<usize>,
    depth: Vec<isize>,
    /// A segment tree of minimum depths: the root is 1, the leaves start at
    /// `tree.len() / 2`.
    tree: Vec<isize>,
}

impl Closers {
    fn push(&mut self, at: usize, depth: isize) {
        self.at.push(at);
        self.depth.push(depth);
    }

    fn build(&mut self) {
        // An empty tree finds nothing, and most lines have no closers.
        if self.depth.is_empty() {
            return;
        }
        let leaves = self.depth.len().next_power_of_two();
        let mut tree = vec![isize::MAX; leaves];
        tree.extend_from_slice(&self.depth);
        tree.resize(2 * leaves, isize::MAX);
        for node in (1..leaves).rev() {
            let low = |child| tree.get(child).copied().unwrap_or(isize::MAX);
            let least = low(2 * node).min(low(2 * node + 1));
            if let Some(slot) = tree.get_mut(node) {
                *slot = least;
            }
        }
        self.tree = tree;
    }

    /// The first closer in `from..limit` that is at most `depth` deep, or the
    /// first one at all if every one is deeper.
    fn find(&self, from: usize, limit: usize, depth: isize) -> Option<usize> {
        let first = self.at.partition_point(|&at| at < from);
        let any = self.at.get(first).copied().filter(|&at| at < limit)?;
        let outside = self
            .first_at_most(first, depth)
            .and_then(|number| self.at.get(number).copied())
            .filter(|&at| at < limit);
        Some(outside.unwrap_or(any))
    }

    /// The first closer from number `first` on that is at most `depth` deep.
    fn first_at_most(&self, first: usize, depth: isize) -> Option<usize> {
        let leaves = self.tree.len() / 2;
        let deeper = |node: usize| self.tree.get(node).is_none_or(|&least| least > depth);
        let mut node = leaves + first;
        while deeper(node) {
            // Up past the right children, then to the sibling on the right.
            while node % 2 == 1 {
                node /= 2;
            }
            if node == 0 {
                return None;
            }
            node += 1;
        }
        while node < leaves {
            node *= 2;
            if deeper(node) {
                node += 1;
            }
        }
        Some(node - leaves)
    }
}

/// What the searches need of one text. A backslash and the byte after it are
/// one token. Every search starts after a byte that is not a backslash, where
/// a token starts however the text is read.
struct Index {
    dollar: Closers,
    dollars: Closers,
    paren: Closers,
    bracket: Closers,
    /// The `\[` tokens.
    openers: Vec<usize>,
    /// Each brace and the depth after it.
    braces: Vec<(usize, isize)>,
    /// The starts of the backtick runs, by their length.
    ticks: HashMap<usize, Vec<usize>>,
}

impl Index {
    fn new(text: &str) -> Self {
        let bytes = text.as_bytes();
        let mut index = Self {
            dollar: Closers::default(),
            dollars: Closers::default(),
            paren: Closers::default(),
            bracket: Closers::default(),
            openers: Vec::new(),
            braces: Vec::new(),
            ticks: HashMap::new(),
        };
        let mut depth = 0;
        let mut at = 0;
        while let Some(&byte) = bytes.get(at) {
            let next = bytes.get(at + 1);
            match byte {
                b'\\' => {
                    match next {
                        Some(b')') => index.paren.push(at, depth),
                        Some(b']') => index.bracket.push(at, depth),
                        Some(b'[') => index.openers.push(at),
                        _ => {}
                    }
                    at += 1;
                }
                b'$' => {
                    index.dollar.push(at, depth);
                    if next == Some(&b'$') {
                        index.dollars.push(at, depth);
                    }
                }
                b'{' | b'}' => {
                    depth += if byte == b'{' { 1 } else { -1 };
                    index.braces.push((at, depth));
                }
                _ => {}
            }
            at += 1;
        }
        index.dollar.build();
        index.dollars.build();
        index.paren.build();
        index.bracket.build();
        // Backtick runs are read raw: a backslash does not escape in code.
        let mut run = 0;
        for (at, &byte) in bytes.iter().enumerate() {
            if byte == b'`' {
                run += 1;
                if bytes.get(at + 1) != Some(&b'`') {
                    index.ticks.entry(run).or_default().push(at + 1 - run);
                    run = 0;
                }
            }
        }
        index
    }

    /// The closer of a `kind` formula whose content starts at `from`. One
    /// inside braces counts only if none is outside them.
    fn closer(&self, kind: Kind, from: usize, limit: usize) -> Option<usize> {
        let closers = match kind {
            Kind::Dollar => &self.dollar,
            Kind::Dollars => &self.dollars,
            Kind::Paren => &self.paren,
            Kind::Bracket => &self.bracket,
        };
        let before = self.braces.partition_point(|&(at, _)| at < from);
        let depth = before
            .checked_sub(1)
            .and_then(|last| self.braces.get(last))
            .map_or(0, |&(_, depth)| depth);
        closers.find(from, limit, depth)
    }

    /// The first run of exactly `length` backticks from `from` on.
    fn backticks(&self, length: usize, from: usize) -> Option<usize> {
        let runs = self.ticks.get(&length)?;
        runs.get(runs.partition_point(|&at| at < from)).copied()
    }

    /// Whether a `\[` token starts in `from..to`.
    fn has_bracket_opener(&self, from: usize, to: usize) -> bool {
        let first = self.openers.partition_point(|&at| at < from);
        self.openers.get(first).is_some_and(|&at| at < to)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::testing::{assert_linear, check_invariants, run_fixtures};
    use super::super::{DocKind, RegionSettings, Regions, extract};
    use super::{Index, Kind};

    fn markdown(text: &str) -> Regions {
        let found = extract(DocKind::Markdown, text, &RegionSettings::default());
        check_invariants(text, &found);
        found
    }

    /// The trimmed engine texts of the closed regions.
    fn formulas(text: &str) -> Vec<String> {
        markdown(text)
            .closed
            .iter()
            .map(|region| region.text(text).trim().to_owned())
            .collect()
    }

    #[test]
    fn fixtures() {
        run_fixtures(include_str!("../../tests/fixtures/regions.json"));
    }

    // The Markdown of `rust/oracle/notes-selftest.mjs`, with another word.
    const NOTES: &str = r"# Notes

Inline $\text{Word} + 1$, shown \(\message{Word}\) and undefined $\Word$.

A disagreement, $\tmspace+{1mu}{Word}$, twice: $\tmspace+{1mu}{Word}$.

$$
\begin{Word} x \end{Word}
$$

\[
\genfrac!!{}{0}{Word}{b}
\]

> A quote with a block:
> $$
> \errmessage{Word}
> $$

Costs \$5, code `$not Word$`, and an empty one: $$ $$

```tex
$$ \tmspace+{1mu}{Word fenced} $$
```

> ~~~
> $\tmspace+{1mu}{Word quoted}$
> ~~~
";

    const BLOCKS: &str = r"- ```sh
  echo $HOME/$USER
  ```

$a$ and

1. ```
   $code$
   ```

$b$

- > ```
  > $code$
  > ```

$c$

Adjacent $d$$e$ here.
> $$
> f
> $$
> and prose between
> $$
> g
> $$

h $$ prose
> $$
> i
> $$

so $$ j
k $$
> $$
> l
> $$

\[
m
> 0
\]
";

    const NAMES: &str = r"$\def\Word{\tmspace+{1mu}{1em}}\Word$

$\def\a#1{}\a{\begin{Word}}$
";

    #[test]
    fn notes_selftest_folders() {
        assert_eq!(
            formulas("$\\frac{Word}{2}$ and $x^}$\r\n"),
            [r"\frac{Word}{2}", "x^}"]
        );
        let mut expected: Vec<String> = (0..250).map(|i| format!("x_{{{i}}}")).collect();
        expected.push("x^}".to_owned());
        let many = format!("${}$\n", expected.join("$\n$"));
        assert_eq!(formulas(&many), expected);
    }

    #[test]
    fn a_display_opener_holds_past_any_whitespace() {
        // Held: the open region runs over the blank line to the segment end.
        for first in ["  \\[ a", "a \\[  ", "\u{a0}\\[ a", "a \\[\u{3000}"] {
            let text = format!("{first}\n\nb");
            assert_eq!(markdown(&text).open[0].limit, text.len(), "{first:?}");
        }
        let text = "a \\[ b  \n\nc";
        assert_eq!(markdown(text).open[0].limit, 8);
    }

    #[test]
    fn a_blank_last_line_needs_a_line_end_to_end_a_paragraph() {
        for (text, limit) in [
            ("$a{\n", 4),
            ("$a{\n  ", 6),
            ("$a{\r\n \t", 7),
            ("$a{\n  \n", 3),
            ("$a{\n\nb", 3),
            // The fence ends the segment, but the blank line has its line end.
            ("$a{\n \n```", 3),
        ] {
            assert_eq!(markdown(text).open[0].limit, limit, "{text:?}");
        }
    }

    #[test]
    fn notes_selftest_formulas() {
        let notes = [
            r"\text{Word} + 1",
            r"\message{Word}",
            r"\Word",
            r"\tmspace+{1mu}{Word}",
            r"\tmspace+{1mu}{Word}",
            r"\begin{Word} x \end{Word}",
            r"\genfrac!!{}{0}{Word}{b}",
            r"\errmessage{Word}",
            "",
        ];
        let blocks = [
            "a", "b", "c", "d", "e", "f", "g", "i", "j\nk", "l", "m\n> 0",
        ];
        let names = [
            r"\def\Word{\tmspace+{1mu}{1em}}\Word",
            r"\def\a#1{}\a{\begin{Word}}",
        ];
        for (document, expected) in [
            (NOTES, &notes[..]),
            (BLOCKS, &blocks[..]),
            (NAMES, &names[..]),
        ] {
            assert_eq!(formulas(document), expected);
            for end in ["\r\n", "\r"] {
                let found: Vec<String> = formulas(&document.replace('\n', end))
                    .iter()
                    .map(|formula| formula.replace(end, "\n"))
                    .collect();
                assert_eq!(found, expected, "{end:?}");
            }
        }
    }

    #[test]
    fn math_fences_in_quotes_and_with_empty_bodies() {
        let text = "> ```math\n> a\n> b\n> ```\n";
        let found = markdown(text);
        assert_eq!(found.closed[0].text(text), "a\n  b\n");
        assert_eq!(found.closed.len(), 1);

        let found = markdown("```math\n```");
        assert_eq!((found.closed[0].start, found.closed[0].end), (8, 8));

        // The quote ends the fence, and the text after it is scanned.
        let text = "> ```math\n> a\n$x$";
        let found = markdown(text);
        assert_eq!((found.open[0].start, found.open[0].limit), (12, 13));
        assert_eq!(formulas(text), ["x"]);

        for text in ["```math", "```math\n", "> ```math"] {
            let found = markdown(text);
            let open = &found.open[0];
            assert_eq!((open.start, open.limit), (text.len(), text.len()));
        }
    }

    #[test]
    fn a_quote_mark_inside_a_fence_does_not_end_it() {
        assert_eq!(formulas("```\n> a\n```\n$x$"), ["x"]);
        assert_eq!(formulas("> ```\n> > $a$\n> ```\n> $x$"), ["x"]);
    }

    #[test]
    fn settings_choose_fences_and_brackets() {
        let settings = RegionSettings {
            math_fences: vec!["latex".to_owned()],
            brackets: false,
        };
        let text = "```latex x\na\n```\n~~~math\nb\n~~~\n\\(c\\) \\[d\\] $e$";
        let found = extract(DocKind::Markdown, text, &settings);
        check_invariants(text, &found);
        let texts: Vec<_> = found
            .closed
            .iter()
            .map(|region| region.text(text))
            .collect();
        assert_eq!(texts, ["a\n", "e"]);
        assert_eq!(found.open, []);
    }

    #[test]
    fn unfinished_display_openers_turn_checking_off() {
        let checks = |text| -> Vec<bool> {
            let found = markdown(text);
            found.closed.iter().map(|region| region.check).collect()
        };
        assert_eq!(checks("$$a$$ $b$ \\[c\\]"), [true, true, true]);
        assert_eq!(checks("$$a$$ $b$ \\[c"), [false, true]);
        assert_eq!(checks("\\[ a \\[ b \\]"), [false]);
        assert_eq!(checks("\\[ a \\\\[1pt] b \\]"), [true]);
        // A fence ends the segment and with it the doubt.
        assert_eq!(checks("$$a$$\n```\n```\n$$"), [true]);
    }

    #[test]
    fn front_matter_needs_its_closing_line() {
        assert_eq!(formulas("---\n$x$\n...\n$y$"), ["y"]);
        assert_eq!(formulas("---\n$x$\n"), ["x"]);
        assert_eq!(formulas("\n---\n$x$\n---"), ["x"]);
    }

    /// The closer search of `notes.mjs`, which rescans for each opener.
    fn rescan(text: &[u8], from: usize, limit: usize, closer: &[u8]) -> Option<usize> {
        let (mut depth, mut inside, mut at) = (0, None, from);
        while at < limit {
            if text[at..].starts_with(closer) {
                if depth <= 0 {
                    return Some(at);
                }
                inside = inside.or(Some(at));
            }
            match text[at] {
                b'\\' => at += 1,
                b'{' => depth += 1,
                b'}' => depth -= 1,
                _ => {}
            }
            at += 1;
        }
        inside
    }

    /// A seeded xorshift string of `pieces`.
    fn random(seed: &mut u64, pieces: &[&str], most: u64) -> String {
        let mut next = |below: u64| {
            *seed ^= *seed << 13;
            *seed ^= *seed >> 7;
            *seed ^= *seed << 17;
            *seed % below
        };
        let count = next(most);
        (0..count)
            .map(|_| pieces[usize::try_from(next(pieces.len() as u64)).expect("small")])
            .collect()
    }

    #[test]
    fn the_indexed_closer_search_matches_a_rescan() {
        let pieces = ["$", "{", "}", "\\", ")", "]", "a"];
        let mut seed = 0x9e37_79b9_7f4a_7c15;
        for _ in 0..4000 {
            let text = random(&mut seed, &pieces, 40);
            let index = Index::new(&text);
            let bytes = text.as_bytes();
            for from in 1..=bytes.len() {
                if bytes[from - 1] == b'\\' {
                    continue;
                }
                for (kind, closer) in [
                    (Kind::Dollar, "$"),
                    (Kind::Dollars, "$$"),
                    (Kind::Paren, "\\)"),
                    (Kind::Bracket, "\\]"),
                ] {
                    for limit in [bytes.len(), bytes.len() / 2] {
                        assert_eq!(
                            index.closer(kind, from, limit),
                            rescan(bytes, from, limit, closer.as_bytes()),
                            "{text:?} {closer} {from} {limit}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn random_documents_keep_the_invariants() {
        let pieces = [
            "$", "$$", "\\[", "\\]", "\\(", "\\)", "\\", "{", "}", "`", "```", "~~~", "math",
            "---", "> ", ">", "- ", "1. ", " ", "\t", "\n", "\r\n", "\r", "a", "5", "é", "😀",
        ];
        let mut seed = 0x2545_f491_4f6c_dd1d;
        for _ in 0..20_000 {
            markdown(&random(&mut seed, &pieces, 60));
        }
    }

    #[test]
    #[ignore = "timing: run in release"]
    fn linear_time() {
        for unit in [
            "$a ",
            "$a{",
            "`a ",
            "{",
            "$",
            "\\[",
            "\\(a{",
            "$$\n",
            "> $$\n",
            "```math\n",
        ] {
            assert_linear(DocKind::Markdown, unit);
        }
    }

    /// Many unclosed openers on one line with long runs of whitespace. A linear
    /// scan takes milliseconds and a quadratic one many seconds, so the bound
    /// holds in debug builds on a loaded machine.
    #[test]
    fn long_whitespace_runs_are_scanned_once() {
        let spaces = " ".repeat(1 << 15);
        let openers = "\\[".repeat(1 << 15);
        for text in [
            format!("{spaces}{openers}{spaces}"),
            format!("{spaces}{spaces}{openers}"),
            format!("{openers}{spaces}{spaces}"),
        ] {
            let start = Instant::now();
            let found = extract(DocKind::Markdown, &text, &RegionSettings::default());
            let taken = start.elapsed();
            assert_eq!(found.open.len(), 1 << 15);
            assert!(taken < Duration::from_secs(3), "{taken:?}");
        }
    }
}
