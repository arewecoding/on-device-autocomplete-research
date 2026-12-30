//! Where the math is in a document (design 7). Pure: no protocol types.

mod latex;
mod markdown;

use std::borrow::Cow;
use std::ops::Range;

use katex_complete::MathMode;

/// A region over this is neither checked nor completed.
pub(crate) const MAX_REGION_BYTES: usize = 64 << 10;

/// The rules a document is read by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DocKind {
    Markdown,
    Latex,
    /// Tracked but never analysed.
    Off,
}

/// The Markdown settings of extraction. LaTeX has none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RegionSettings {
    /// Fence info words whose body is display math.
    pub math_fences: Vec<String>,
    /// Whether `\(…\)` and `\[…\]` are math.
    pub brackets: bool,
}

impl Default for RegionSettings {
    fn default() -> Self {
        Self {
            math_fences: vec!["math".to_owned()],
            brackets: true,
        }
    }
}

/// One formula.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Region {
    /// The document byte of the first content byte.
    pub start: usize,
    /// The document byte just after the content.
    pub end: usize,
    pub mode: MathMode,
    /// `false`: completion only.
    pub check: bool,
    /// Document bytes the engine sees as spaces: sorted, disjoint, ASCII and
    /// inside `start..end`.
    pub masked: Vec<Range<usize>>,
}

/// An opener with no accepted closer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OpenRegion {
    /// Just after the opener.
    pub start: usize,
    /// The end of the paragraph or segment, clipped at the next region.
    pub limit: usize,
    pub mode: MathMode,
    /// As [`Region::masked`], inside `start..limit`.
    pub masked: Vec<Range<usize>>,
}

/// The regions of a document, each list sorted and all of them disjoint.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Regions {
    pub closed: Vec<Region>,
    pub open: Vec<OpenRegion>,
}

/// What [`update`] needs of an extraction besides its regions.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct State(Option<markdown::State>);

/// The one stretch of a text that changed: `old[start..old_end]` became
/// `new[start..new_end]`, and the rest is the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Edit {
    pub start: usize,
    pub old_end: usize,
    pub new_end: usize,
}

impl Edit {
    /// The smallest such stretch, in bytes; its ends need not be character
    /// boundaries.
    pub(crate) fn between(old: &str, new: &str) -> Self {
        let (old, new) = (old.as_bytes(), new.as_bytes());
        let shorter = old.len().min(new.len());
        // Whole blocks first: comparing slices is much faster than bytes.
        let mut start = 0;
        for (a, b) in old.chunks(64).zip(new.chunks(64)) {
            if a != b {
                break;
            }
            start += a.len().min(b.len());
        }
        while start < shorter && old.get(start) == new.get(start) {
            start += 1;
        }
        let mut same = 0;
        for (a, b) in old.rchunks(64).zip(new.rchunks(64)) {
            if a != b || same + a.len() > shorter - start {
                break;
            }
            same += a.len();
        }
        while same < shorter - start
            && old.get(old.len() - 1 - same) == new.get(new.len() - 1 - same)
        {
            same += 1;
        }
        Self {
            start,
            old_end: old.len() - same,
            new_end: new.len() - same,
        }
    }
}

/// [`extract`], keeping what a later [`update`] needs.
pub(crate) fn analyse(kind: DocKind, text: &str, settings: &RegionSettings) -> (Regions, State) {
    if kind == DocKind::Markdown {
        let (regions, state) = markdown::analyse(text, settings);
        (regions, State(Some(state)))
    } else {
        (extract(kind, text, settings), State(None))
    }
}

/// The change from the extraction that `state` is of to that of `text`, which
/// `edit` turned the old text into; `None` if `text` has to be analysed whole,
/// as a LaTeX document always is. The settings must be the same.
pub(crate) fn update(
    state: &State,
    edit: &Edit,
    text: &str,
    settings: &RegionSettings,
) -> Option<Patch> {
    let state = state.0.as_ref()?;
    markdown::update(state, edit, text, settings).map(Patch)
}

/// The new part of an updated extraction.
pub(crate) struct Patch(markdown::Patch);

impl Patch {
    /// Makes `regions` and `state`, which [`update`] read, those of `text`.
    pub(crate) fn apply(self, text: &str, regions: &mut Regions, state: &mut State) {
        if let Some(state) = &mut state.0 {
            self.0.apply(text, regions, state);
        }
    }

    /// How many bytes were walked.
    #[cfg(test)]
    pub(crate) fn walked(&self, text: &str) -> usize {
        self.0.walked(text)
    }
}

/// The regions of `text`.
pub(crate) fn extract(kind: DocKind, text: &str, settings: &RegionSettings) -> Regions {
    match kind {
        DocKind::Markdown => markdown::extract(text, settings),
        DocKind::Latex => latex::extract(text),
        DocKind::Off => Regions::default(),
    }
}

impl Region {
    /// The engine's text: the document slice with the masked bytes as spaces,
    /// as long as the slice. It borrows when nothing is masked. A region that
    /// does not fit `doc` gives an empty text.
    pub(crate) fn text<'a>(&self, doc: &'a str) -> Cow<'a, str> {
        let empty = Cow::Borrowed("");
        let Some(slice) = doc.get(self.start..self.end) else {
            return empty;
        };
        if self.masked.is_empty() {
            return Cow::Borrowed(slice);
        }
        let mut text = String::with_capacity(slice.len());
        let mut at = 0;
        for range in &self.masked {
            let (Some(from), Some(to)) = (
                range.start.checked_sub(self.start),
                range.end.checked_sub(self.start),
            ) else {
                return empty;
            };
            let (Some(before), Some(hidden)) = (slice.get(at..from), slice.get(from..to)) else {
                return empty;
            };
            text.push_str(before);
            text.extend(std::iter::repeat_n(' ', hidden.len()));
            at = to;
        }
        text.push_str(slice.get(at..).unwrap_or_default());
        Cow::Owned(text)
    }
}

/// The region that completion at the document byte `cursor` works in; `None`
/// outside math. A closed region holds both of its ends. An open region comes
/// back cut at the end of the cursor's line, with `check` off.
pub(crate) fn lookup(regions: &Regions, text: &str, cursor: usize) -> Option<Region> {
    let masked = |ranges: &[Range<usize>]| ranges.iter().any(|range| range.contains(&cursor));
    if let Some(region) = regions
        .closed
        .iter()
        .find(|region| region.start <= cursor && cursor <= region.end)
    {
        return (!masked(&region.masked)).then(|| region.clone());
    }
    let open = regions
        .open
        .iter()
        .rev()
        .find(|open| open.start <= cursor && cursor <= open.limit)?;
    if masked(&open.masked) {
        return None;
    }
    let rest = text.get(cursor..)?;
    let line_end = cursor + rest.find(['\n', '\r']).unwrap_or(rest.len());
    let end = line_end.min(open.limit);
    Some(Region {
        start: open.start,
        end,
        mode: open.mode,
        check: false,
        masked: open
            .masked
            .iter()
            .filter(|range| range.end <= end)
            .cloned()
            .collect(),
    })
}

/// The fixture loader and the invariant checker of the region tests.
///
/// A fixture file is a JSON array of rows of design 7.5:
///
/// ```json
/// [{ "id": "R25", "kind": "markdown", "text": "> $$\n> a\n> $$",
///    "regions": [{ "mode": "display", "text": "\n··a\n··" }] }]
/// ```
///
/// `regions` holds the closed and the open ones in document order. Each takes
/// `mode` (`inline` or `display`), `text`, and optionally `open` (default
/// false; its text runs from `start` to `limit`), `check` (default true,
/// closed only) and `at` (the byte offset, for an empty or ambiguous text; an
/// empty text must have it). In `text`, `·` is a masked byte. Without `at`, a
/// text is its first occurrence after the previous region. A row may set
/// `mathFences` and `brackets`. An unknown key or a value of the wrong type
/// fails the row.
#[cfg(test)]
pub(crate) mod testing {
    use std::ops::Range;
    use std::time::{Duration, Instant};

    use katex_complete::MathMode;
    use serde_json::Value;

    use super::{DocKind, OpenRegion, Region, RegionSettings, Regions, extract};

    /// Runs every row of a fixture file: the expected regions and the
    /// invariants.
    pub(crate) fn run_fixtures(json: &str) {
        let rows: Vec<Value> = serde_json::from_str(json).expect("a JSON array");
        assert_ne!(rows.len(), 0);
        for row in &rows {
            let id = row["id"].as_str().expect("id");
            let text = row["text"].as_str().expect("text");
            let kind = match row["kind"].as_str() {
                Some("markdown") => DocKind::Markdown,
                Some("latex") => DocKind::Latex,
                _ => panic!("{id}: kind"),
            };
            let found = extract(kind, text, &settings(row));
            assert_eq!(found, expected(row), "{id}");
            check_invariants(text, &found);
        }
    }

    fn settings(row: &Value) -> RegionSettings {
        let mut settings = RegionSettings::default();
        if let Some(fences) = row.get("mathFences") {
            settings.math_fences = fences
                .as_array()
                .expect("mathFences")
                .iter()
                .map(|fence| fence.as_str().expect("fence").to_owned())
                .collect();
        }
        settings.brackets = flag(row, "brackets", settings.brackets);
        settings
    }

    /// The boolean at `key`, or `default` when the key is absent.
    fn flag(object: &Value, key: &str, default: bool) -> bool {
        object.get(key).map_or(default, |value| {
            value
                .as_bool()
                .unwrap_or_else(|| panic!("{key}: not a boolean"))
        })
    }

    /// Panics if `value` is not an object with only `known` keys.
    fn check_keys(value: &Value, known: &[&str]) {
        for key in value.as_object().expect("an object").keys() {
            assert!(known.contains(&key.as_str()), "unknown key {key:?}");
        }
    }

    /// The regions that a row describes.
    pub(crate) fn expected(row: &Value) -> Regions {
        check_keys(
            row,
            &["id", "kind", "text", "regions", "mathFences", "brackets"],
        );
        let id = row["id"].as_str().expect("id");
        let doc = row["text"].as_str().expect("text");
        let mut regions = Regions::default();
        let mut from = 0;
        for region in row["regions"].as_array().expect("regions") {
            check_keys(region, &["mode", "text", "open", "check", "at"]);
            let text = region["text"].as_str().expect("region text");
            let at = region.get("at").map(|at| {
                let at = at.as_u64().expect("at: not an offset");
                usize::try_from(at).expect("at")
            });
            assert!(at.is_some() || !text.is_empty(), "{id}: empty needs `at`");
            let (start, end, masked) = match at {
                Some(at) => match_at(doc, at, text),
                None => (from..doc.len())
                    .filter(|&at| doc.is_char_boundary(at))
                    .find_map(|at| match_at(doc, at, text)),
            }
            .unwrap_or_else(|| panic!("{id}: text {text:?} is not in the document"));
            from = end;
            let mode = match region["mode"].as_str() {
                Some("inline") => MathMode::Inline,
                Some("display") => MathMode::Display,
                _ => panic!("{id}: mode"),
            };
            if flag(region, "open", false) {
                assert!(region.get("check").is_none(), "{id}: `check` on open");
                regions.open.push(OpenRegion {
                    start,
                    limit: end,
                    mode,
                    masked,
                });
            } else {
                regions.closed.push(Region {
                    start,
                    end,
                    mode,
                    check: flag(region, "check", true),
                    masked,
                });
            }
        }
        regions
    }

    /// Where a text matched: start, end and masked bytes.
    type Match = Option<(usize, usize, Vec<Range<usize>>)>;

    /// Matches `text` at byte `start`, each `·` standing for one masked byte;
    /// adjacent masked bytes make one range.
    fn match_at(doc: &str, start: usize, text: &str) -> Match {
        doc.get(start..)?;
        let mut at = start;
        let mut masked: Vec<Range<usize>> = Vec::new();
        for c in text.chars() {
            let found = doc.get(at..)?.chars().next();
            if c == '·' {
                found.filter(|&found| is_prefix(found))?;
                match masked.last_mut() {
                    Some(last) if last.end == at => last.end += 1,
                    _ => masked.push(at..at + 1),
                }
                at += 1;
            } else {
                found.filter(|&found| found == c)?;
                at += c.len_utf8();
            }
        }
        Some((start, at, masked))
    }

    /// Whether `c` can be part of a line's quote prefix.
    fn is_prefix(c: char) -> bool {
        matches!(c, ' ' | '\t' | '>' | '-' | '*' | '+' | '.' | ')') || c.is_ascii_digit()
    }

    /// Panics unless the regions are sorted, disjoint, on character
    /// boundaries, masked only in quote prefixes, and keep the length.
    pub(crate) fn check_invariants(doc: &str, regions: &Regions) {
        let closed = regions.closed.iter().cloned();
        let open = regions.open.iter().map(|open| Region {
            start: open.start,
            end: open.limit,
            mode: open.mode,
            check: false,
            masked: open.masked.clone(),
        });
        assert!(regions.closed.is_sorted_by_key(|region| region.start));
        assert!(regions.open.is_sorted_by_key(|open| open.start));
        let mut all: Vec<Region> = closed.chain(open).collect();
        all.sort_by_key(|region| (region.start, region.end));
        let mut previous = 0;
        for region in &all {
            let (start, end) = (region.start, region.end);
            assert!(previous <= start, "regions overlap at byte {start}");
            assert!(start <= end && end <= doc.len(), "bad bounds at {start}");
            assert!(doc.is_char_boundary(start) && doc.is_char_boundary(end));
            previous = end;
            let mut after = start;
            for range in &region.masked {
                assert!(after <= range.start && range.start < range.end && range.end <= end);
                after = range.end;
                let before = doc.get(..range.start).expect("boundary");
                let line = before.rfind(['\n', '\r']).map_or(0, |at| at + 1);
                let prefix = doc.get(line..range.end).expect("boundary");
                assert!(prefix.chars().all(is_prefix), "masked outside a prefix");
            }
            assert_eq!(region.text(doc).len(), end - start);
        }
    }

    /// For the ignored linear-time tests: 1 MB of `unit` repeated takes at
    /// most 2.5 times as long as half of it. Run in release.
    pub(crate) fn assert_linear(kind: DocKind, unit: &str) {
        let time = |bytes: usize| -> Duration {
            let text = unit.repeat(bytes / unit.len());
            (0..5)
                .map(|_| {
                    let start = Instant::now();
                    std::hint::black_box(extract(kind, &text, &RegionSettings::default()));
                    start.elapsed()
                })
                .min()
                .expect("five runs")
        };
        // Four times the input: a linear scan takes about 4x as long, a
        // quadratic one about 16x. The 8x limit leaves room for a loaded
        // machine, and the floor keeps timer noise out of very fast scans.
        let (small, large) = (time(1 << 20), time(1 << 22));
        let limit = small.mul_f64(8.0).max(Duration::from_millis(20));
        assert!(large <= limit, "{unit:?}: {small:?} then {large:?}");
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use katex_complete::MathMode;
    use serde_json::json;

    use super::testing::{check_invariants, expected};
    use super::{DocKind, OpenRegion, Region, RegionSettings, Regions, extract, lookup};

    /// A display block in a quote: `> $$`, `> a`, `> $$`.
    const QUOTED: &str = "> $$\n> a\n> $$";

    fn quoted() -> Region {
        Region {
            start: 4,
            end: 11,
            mode: MathMode::Display,
            check: true,
            masked: vec![5..7, 9..11],
        }
    }

    #[test]
    fn text_borrows_or_masks() {
        let mut region = quoted();
        let text = region.text(QUOTED);
        assert_eq!(text, "\n  a\n  ");
        assert_eq!(text.len(), region.end - region.start);
        region.masked.clear();
        assert!(matches!(region.text(QUOTED), Cow::Borrowed("\n> a\n> ")));
        region.end = 100;
        assert_eq!(region.text(QUOTED), "");
    }

    #[test]
    fn a_region_that_does_not_fit_has_an_empty_text() {
        for (start, end, mask) in [
            (4, 100, 5..7),
            (4, usize::MAX, 5..7),
            (11, 4, 5..7),
            (4, 11, 2..3),
            (4, 11, 9..usize::MAX),
            (4, 11, std::ops::Range { start: 7, end: 5 }),
        ] {
            let region = Region {
                start,
                end,
                masked: std::iter::once(mask.clone()).collect(),
                ..quoted()
            };
            assert_eq!(region.text(QUOTED), "", "{start} {end} {mask:?}");
        }
    }

    #[test]
    fn the_loader_rejects_bad_rows() {
        let good = json!({
            "id": "x", "kind": "markdown", "text": "$a$",
            "regions": [{ "mode": "inline", "text": "a" }],
        });
        assert_eq!(expected(&good).closed.len(), 1);
        for (pointer, key, value) in [
            ("", "Brackets", json!(true)),
            ("/regions/0", "Open", json!(true)),
            ("/regions/0", "open", json!("true")),
            ("/regions/0", "check", json!("false")),
            ("/regions/0", "at", json!("1")),
        ] {
            let mut row = good.clone();
            row.pointer_mut(pointer).expect("there")[key] = value;
            assert!(
                std::panic::catch_unwind(|| expected(&row)).is_err(),
                "{key}"
            );
        }
        let mut row = good;
        row["regions"][0]["open"] = json!(true);
        row["regions"][0]["check"] = json!(true);
        assert!(std::panic::catch_unwind(|| expected(&row)).is_err());
    }

    #[test]
    fn closed_regions_hold_both_ends_but_not_masked_bytes() {
        let regions = Regions {
            closed: vec![quoted()],
            open: Vec::new(),
        };
        let at = |cursor| lookup(&regions, QUOTED, cursor);
        assert_eq!(at(3), None);
        assert_eq!(at(4), Some(quoted()));
        assert_eq!(at(5), None);
        assert_eq!(at(6), None);
        assert_eq!(at(7), Some(quoted()));
        assert_eq!(at(11), Some(quoted()));
        assert_eq!(at(12), None);
    }

    #[test]
    fn an_open_region_is_cut_at_the_line_end_or_the_limit() {
        let text = "$\\al b\r\nc";
        let open = |start, limit| OpenRegion {
            start,
            limit,
            mode: MathMode::Inline,
            masked: Vec::new(),
        };
        let mut regions = Regions {
            closed: Vec::new(),
            open: vec![open(1, text.len())],
        };
        let found = lookup(&regions, text, 3).expect("in math");
        assert_eq!((found.start, found.end, found.check), (1, 6, false));
        assert_eq!(found.text(text), "\\al b");
        assert_eq!(lookup(&regions, text, 0), None);
        assert_eq!(lookup(&regions, text, 9).map(|region| region.end), Some(9));
        regions.open = vec![open(1, 4)];
        assert_eq!(lookup(&regions, text, 4).map(|region| region.end), Some(4));
        assert_eq!(lookup(&regions, text, 5), None);
    }

    #[test]
    fn the_last_open_region_wins_and_a_closed_one_goes_first() {
        let text = "$5 and $x$";
        let open = |start| OpenRegion {
            start,
            limit: 7,
            mode: MathMode::Inline,
            masked: Vec::new(),
        };
        let mut regions = Regions {
            closed: Vec::new(),
            open: vec![open(1), open(3)],
        };
        assert_eq!(
            lookup(&regions, text, 4).map(|region| region.start),
            Some(3)
        );
        assert_eq!(
            lookup(&regions, text, 2).map(|region| region.start),
            Some(1)
        );
        regions.closed.push(Region {
            start: 8,
            end: 9,
            mode: MathMode::Inline,
            check: true,
            masked: Vec::new(),
        });
        assert_eq!(
            lookup(&regions, text, 9).map(|region| region.start),
            Some(8)
        );
    }

    #[test]
    fn an_open_region_keeps_only_the_masks_before_its_cut() {
        let regions = Regions {
            closed: Vec::new(),
            open: vec![OpenRegion {
                start: 4,
                limit: QUOTED.len(),
                mode: MathMode::Display,
                masked: vec![5..7, 9..11],
            }],
        };
        let found = lookup(&regions, QUOTED, 7).expect("in math");
        assert_eq!(
            (found.end, found.masked),
            (8, std::iter::once(5..7).collect())
        );
        assert_eq!(lookup(&regions, QUOTED, 9), None);
    }

    #[test]
    fn off_documents_have_no_regions() {
        let found = extract(DocKind::Off, "$x$", &RegionSettings::default());
        assert_eq!(found, Regions::default());
    }

    #[test]
    fn the_loader_finds_masked_open_and_empty_regions() {
        let row = json!({
            "id": "quoted", "text": QUOTED,
            "regions": [{ "mode": "display", "text": "\n··a\n··" }],
        });
        let regions = expected(&row);
        assert_eq!(regions.closed, [quoted()]);
        check_invariants(QUOTED, &regions);

        // In document order; `é` checks that offsets are bytes.
        let row = json!({
            "id": "mixed", "text": "é $\\fr a$y$ $",
            "regions": [
                { "mode": "inline", "text": "\\fr a", "open": true },
                { "mode": "inline", "text": "y", "check": false },
                { "mode": "inline", "text": "", "open": true, "at": 14 },
            ],
        });
        let regions = expected(&row);
        assert_eq!((regions.open[0].start, regions.open[0].limit), (4, 9));
        assert_eq!(
            (regions.closed[0].start, regions.closed[0].check),
            (10, false)
        );
        assert_eq!((regions.open[1].start, regions.open[1].limit), (14, 14));
        check_invariants("é $\\fr a$y$ $", &regions);
    }

    #[test]
    #[should_panic(expected = "regions overlap")]
    fn the_checker_rejects_overlap() {
        let regions = Regions {
            closed: vec![quoted(), quoted()],
            open: Vec::new(),
        };
        check_invariants(QUOTED, &regions);
    }

    #[test]
    #[should_panic(expected = "masked outside a prefix")]
    fn the_checker_rejects_a_mask_over_math() {
        let mut region = quoted();
        region.masked = std::iter::once(7..8).collect();
        let regions = Regions {
            closed: vec![region],
            open: Vec::new(),
        };
        check_invariants(QUOTED, &regions);
    }
}
