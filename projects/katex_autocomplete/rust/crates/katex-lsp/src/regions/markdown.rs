//! Markdown regions (design 7.1): a port of the extraction of
//! `rust/oracle/notes.mjs` with byte offsets. Quote markers are masked rather
//! than stripped out, openers without a closer become open regions, and math
//! fences are display math.
//!
//! The document is cut into segments that formulas cannot cross. A segment's
//! lines, without their quote prefixes, are joined into one text, scanned, and
//! the offsets mapped back. Every search goes through an [`Index`] built once
//! per text, so the scan stays linear (up to a logarithm).
//!
//! After an edit the walk does not start over. It records a [`Mark`] after
//! each blank line that nothing reaches across; [`update`] starts at the last
//! mark before the edit, or without one after the front matter, and stops at
//! the first old mark after it at which the new text is clean too. Everything
//! before and after keeps its regions.

use std::collections::HashMap;
use std::ops::Range;

use katex_complete::MathMode;

use super::{Edit, OpenRegion, Region, RegionSettings, Regions};

/// The regions of a Markdown document.
pub(super) fn extract(text: &str, settings: &RegionSettings) -> Regions {
    analyse(text, settings).0
}

/// A line start where the walk can begin again: the line before it is blank,
/// no fence is open, and no formula of the segment before it reaches across it
/// or could be paired anew by what follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mark {
    /// The first byte of the line.
    at: usize,
    /// The quote depth of the segment.
    depth: usize,
    /// How many closed and open regions come before.
    closed: usize,
    open: usize,
    /// The first byte of the segment's first line.
    segment: usize,
    /// Whether that segment has an unfinished display opener, which is then
    /// after `at` and turns checking off before it too.
    unfinished: bool,
}

/// What [`update`] needs of the last extraction, besides its regions.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct State {
    /// The first byte after the front matter.
    body: usize,
    marks: Vec<Mark>,
}

/// The regions of a Markdown document and the state to update them from.
pub(super) fn analyse(text: &str, settings: &RegionSettings) -> (Regions, State) {
    let body = front_matter_end(text);
    let mut walk = Walk::new(text, settings);
    for line in lines(text, body) {
        walk.line(line);
    }
    walk.finish();
    let state = State {
        body,
        marks: walk.marks,
    };
    (walk.regions, state)
}

/// The change to the regions and the state of a text that `edit` turned into
/// `text`; `None` if it has to be analysed whole. It changes nothing: see
/// [`Patch::apply`].
pub(super) fn update(
    state: &State,
    edit: &Edit,
    text: &str,
    settings: &RegionSettings,
) -> Option<Patch> {
    let body = front_matter_end(text);
    if body != state.body || (body > 0 && edit.start <= body) {
        return None;
    }
    let from = state.marks.partition_point(|mark| mark.at < edit.start);
    let last = from.checked_sub(1).and_then(|last| state.marks.get(last));

    let mut walk = Walk::new(text, settings);
    if let Some(mark) = last {
        walk.depth = mark.depth;
        walk.segment.start = Some(mark.segment);
    }
    // Before the first mark the walk begins as that of the whole text does.
    let restart = last.copied().unwrap_or(Mark {
        at: body,
        depth: 0,
        closed: 0,
        open: 0,
        segment: body,
        unfinished: false,
    });
    let mut reused = None;
    for line in lines(text, restart.at) {
        walk.line(line);
        let after = line.next;
        if after < edit.new_end
            || walk.segment.candidates.last().map(|c| c.line) != Some(after)
            || walk.segment.text.len() < 2 * walk.segment.tried
        {
            continue;
        }
        let old = after - edit.new_end + edit.old_end;
        let Ok(number) = state.marks.binary_search_by_key(&old, |mark| mark.at) else {
            continue;
        };
        let Some(&mark) = state.marks.get(number) else {
            continue;
        };
        if mark.depth != walk.depth {
            continue;
        }
        walk.segment.tried = walk.segment.text.len();
        if walk.converge(after, mark.unfinished) {
            reused = Some((number, mark));
            break;
        }
    }
    if reused.is_none() {
        walk.finish();
    }
    Some(Patch {
        from,
        restart,
        reused,
        first_unfinished: walk.first_unfinished.unwrap_or(false),
        regions: walk.regions,
        marks: walk.marks,
        edit: *edit,
    })
}

/// The new part of an updated extraction.
pub(crate) struct Patch {
    /// How many marks stay before the walked part, and where the walk began:
    /// the last of them, or the body's start without one.
    from: usize,
    restart: Mark,
    /// The old mark from which on everything is kept, and its number.
    reused: Option<(usize, Mark)>,
    /// Whether the segment of `restart` now has an unfinished display opener.
    first_unfinished: bool,
    /// The regions and marks of the walked part; the marks count the regions
    /// from its start.
    regions: Regions,
    marks: Vec<Mark>,
    edit: Edit,
}

impl Patch {
    /// How many bytes were walked.
    #[cfg(test)]
    pub(super) fn walked(&self, text: &str) -> usize {
        let end = self.reused.map_or(text.len(), |_| {
            self.marks.last().map_or(text.len(), |mark| mark.at)
        });
        end - self.restart.at
    }

    /// Splices the walked part into the old `regions` and `state`, which
    /// become those of `text`.
    pub(super) fn apply(self, text: &str, regions: &mut Regions, state: &mut State) {
        let Self {
            from,
            restart,
            reused,
            first_unfinished,
            regions: new,
            mut marks,
            edit,
        } = self;
        for mark in &mut marks {
            mark.closed += restart.closed;
            mark.open += restart.open;
        }
        let (old_closed, old_open, old_marks) = reused.map_or(
            (regions.closed.len(), regions.open.len(), state.marks.len()),
            |(number, mark)| (mark.closed, mark.open, number + 1),
        );
        let moved = |at: usize| at - edit.old_end + edit.new_end;
        let masked = |ranges: &mut Vec<Range<usize>>| {
            for range in ranges {
                *range = moved(range.start)..moved(range.end);
            }
        };
        for region in regions.closed.iter_mut().skip(old_closed) {
            region.start = moved(region.start);
            region.end = moved(region.end);
            masked(&mut region.masked);
        }
        for region in regions.open.iter_mut().skip(old_open) {
            region.start = moved(region.start);
            region.limit = moved(region.limit);
            masked(&mut region.masked);
        }
        let closed_end = restart.closed + new.closed.len();
        let open_end = restart.open + new.open.len();
        // The mark at the end of the walk stands for the reused one.
        if let Some((_, old)) = reused {
            let segment = marks.last().map_or(restart.segment, |mark| mark.segment);
            for mark in state.marks.iter_mut().skip(old_marks) {
                mark.at = moved(mark.at);
                mark.segment = if mark.segment == old.segment {
                    segment
                } else {
                    moved(mark.segment)
                };
                mark.closed = mark.closed - old.closed + closed_end;
                mark.open = mark.open - old.open + open_end;
            }
        }
        regions
            .closed
            .splice(restart.closed..old_closed, new.closed);
        regions.open.splice(restart.open..old_open, new.open);
        state.marks.splice(from..old_marks, marks);

        // What the walk began in the middle of may have gained or lost an
        // unfinished opener further on.
        if restart.unfinished != first_unfinished {
            let first = regions
                .closed
                .partition_point(|region| region.start < restart.segment);
            let prefix = regions.closed.get_mut(first..restart.closed);
            recheck(text, prefix.unwrap_or_default(), first_unfinished);
            for mark in state.marks.iter_mut().take(from).rev() {
                if mark.segment != restart.segment {
                    break;
                }
                mark.unfinished = first_unfinished;
            }
        }
    }
}

/// Sets `check` of the formulas of one segment, which [`Segment::regions`]
/// found with another answer to whether it has an unfinished display opener.
fn recheck(text: &str, regions: &mut [Region], unfinished: bool) {
    for region in regions {
        if region.mode != MathMode::Display {
            continue;
        }
        let bracket = region
            .start
            .checked_sub(2)
            .is_some_and(|at| slice(text, at..region.start) == "\\[");
        let nested = bracket && !Index::new(&region.text(text)).openers.is_empty();
        region.check = !(unfinished || nested);
    }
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

/// The lines of `text` from the line start `from` on, ended by `\n`, `\r\n` or
/// `\r`. A text that ends with a line end has an empty last line.
fn lines(text: &str, from: usize) -> impl Iterator<Item = Line> + '_ {
    let mut from = Some(from);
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

/// The first byte after a `---` block at line 0 that has a closing line; 0
/// without one.
fn front_matter_end(text: &str) -> usize {
    let trimmed = |line: &Line| slice(text, line.start..line.end).trim_end_matches([' ', '\t']);
    let mut lines = lines(text, 0);
    if lines.next().is_none_or(|first| trimmed(&first) != "---") {
        return 0;
    }
    lines
        .find(|line| matches!(trimmed(line), "---" | "..."))
        .map_or(0, |close| close.next)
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Guess {
    kind: Kind,
    holds: bool,
}

/// The display formula open after `line`, given the one open before it.
fn display_after(line: &str, open: Option<Guess>, brackets: bool) -> Option<Guess> {
    // A `$$` alone on its line is most of the display lines of a document and
    // needs no scan: it closes a `$$` formula, or opens one.
    if line.trim_matches([' ', '\t']) == "$$" {
        match open {
            None => {
                return Some(Guess {
                    kind: Kind::Dollars,
                    holds: true,
                });
            }
            Some(Guess {
                kind: Kind::Dollars,
                ..
            }) => return None,
            Some(_) => return open,
        }
    }
    scan_display_after(line, open, brackets)
}

/// [`display_after`] by scanning the line.
fn scan_display_after(line: &str, open: Option<Guess>, brackets: bool) -> Option<Guess> {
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
    marks: Vec<Mark>,
    /// Whether the first segment has an unfinished display opener.
    first_unfinished: Option<bool>,
}

impl<'a> Walk<'a> {
    fn new(text: &'a str, settings: &'a RegionSettings) -> Self {
        Self {
            text,
            settings,
            regions: Regions::default(),
            segment: Segment::default(),
            depth: 0,
            fence: None,
            display: None,
            marks: Vec::new(),
            first_unfinished: None,
        }
    }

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
        let unfinished = self.segment.regions(
            self.settings.brackets,
            self.depth,
            &mut self.regions,
            &mut self.marks,
        );
        self.first_unfinished.get_or_insert(unfinished);
        self.segment = Segment::default();
        self.display = None;
    }

    /// Ends the walk at the line start `after`, if the segment is clean up to
    /// it; the rest of the segment then has `unfinished`. Otherwise nothing
    /// changes.
    fn converge(&mut self, after: usize, unfinished: bool) -> bool {
        let (closed, open) = (self.regions.closed.len(), self.regions.open.len());
        let marks = self.marks.len();
        self.segment.regions(
            self.settings.brackets,
            self.depth,
            &mut self.regions,
            &mut self.marks,
        );
        let clean = self.marks.len() > marks && self.marks.last().is_some_and(|m| m.at == after);
        if !clean {
            self.regions.closed.truncate(closed);
            self.regions.open.truncate(open);
            self.marks.truncate(marks);
            return false;
        }
        if unfinished {
            let new = self.regions.closed.get_mut(closed..).unwrap_or_default();
            recheck(self.text, new, true);
            for mark in self.marks.iter_mut().skip(marks) {
                mark.unfinished = true;
            }
        }
        self.first_unfinished.get_or_insert(unfinished);
        true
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
    /// The first byte of the first line, in the document.
    start: Option<usize>,
    /// The blank lines that a mark may follow.
    candidates: Vec<Candidate>,
    /// The length of `text` when an update last tried to end here, so that
    /// its tries of one segment cost no more than two scans of it.
    tried: usize,
}

/// A blank line of a segment.
struct Candidate {
    /// The first byte of the line after it, in the document.
    line: usize,
    /// Its end, in the segment's text.
    end: usize,
}

impl Segment {
    fn push(&mut self, document: &str, line: Line) {
        let content = slice(document, line.content..line.end);
        // A blank line with no line end does not end a paragraph.
        let blank =
            line.next > line.end && content.bytes().all(|byte| byte == b' ' || byte == b'\t');
        self.start.get_or_insert(line.start);
        if let Some(previous) = self.lines.last() {
            if blank {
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
        if blank {
            self.candidates.push(Candidate {
                line: line.next,
                end: self.last_end,
            });
        }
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

    /// Adds the regions of the segment and the marks in it; returns whether
    /// it has an unfinished display opener.
    fn regions(
        &self,
        brackets: bool,
        depth: usize,
        regions: &mut Regions,
        marks: &mut Vec<Mark>,
    ) -> bool {
        if self.lines.is_empty() {
            return false;
        }
        let index = Index::new(&self.text);
        let found = scan(&self.text, &index, &self.breaks, brackets);
        // An unfinished `$$` or `\[` may have re-paired every later pair.
        let unfinished = found
            .iter()
            .any(|found| found.close.is_none() && found.kind.is_display());
        let mut candidates = self.candidates.iter().peekable();
        // How far the formulas so far reach, and whether one of them may yet
        // be paired with what follows.
        let (mut reach, mut loose) = (0, false);
        let mut mark = |candidate: &Candidate, regions: &Regions| {
            marks.push(Mark {
                at: candidate.line,
                depth,
                closed: regions.closed.len(),
                open: regions.open.len(),
                segment: self.start.unwrap_or_default(),
                unfinished,
            });
        };
        for (number, opener) in found.iter().enumerate() {
            let kind = opener.kind;
            while let Some(candidate) = candidates.next_if(|c| c.end <= opener.at) {
                if !loose && reach <= candidate.end {
                    mark(candidate, regions);
                }
            }
            match opener.close {
                Some(close) => reach = reach.max(close + kind.opener_length()),
                None => loose |= kind.is_display(),
            }
            // A closer inside braces holds only while none follows outside
            // them.
            loose |= !opener.stable;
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
        for candidate in candidates {
            if !loose && reach <= candidate.end {
                mark(candidate, regions);
            }
        }
        unfinished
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
    /// `false` for a display closer that is deeper in braces than its opener.
    stable: bool,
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
        let stable = !kind.is_display()
            || close.is_none_or(|close| index.depth_at(close) <= index.depth_at(at + length));
        found.push(Found {
            at,
            kind,
            close,
            stable,
        });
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
        closers.find(from, limit, self.depth_at(from))
    }

    /// The brace depth before the byte `at`.
    fn depth_at(&self, at: usize) -> isize {
        let before = self.braces.partition_point(|&(brace, _)| brace < at);
        before
            .checked_sub(1)
            .and_then(|last| self.braces.get(last))
            .map_or(0, |&(_, depth)| depth)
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
    use super::{Guess, Index, Kind, display_after, scan_display_after};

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

    // The Markdown of `rust/oracle/notes-selftest.mjs`, with another word and
    // with `\tmspace+{1mu}` where the self-test now has `\raisebox1em x`.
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
    fn a_bare_dollars_line_is_read_as_a_scan_reads_it() {
        let open = |kind, holds| Some(Guess { kind, holds });
        for line in ["$$", "  $$", "$$ \t", "\t$$\t"] {
            for before in [
                None,
                open(Kind::Dollars, true),
                open(Kind::Dollars, false),
                open(Kind::Bracket, true),
                open(Kind::Bracket, false),
            ] {
                for brackets in [false, true] {
                    assert_eq!(
                        display_after(line, before, brackets),
                        scan_display_after(line, before, brackets),
                        "{line:?} {before:?}"
                    );
                }
            }
        }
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
