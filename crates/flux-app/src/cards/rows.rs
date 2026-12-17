//! One changed file's diff as the column's rows, each reached by its
//! index.
//!
//! Part by part, a diff's rows are: before each hunk, a fold of the
//! new file's lines it skipped, when it skipped any; the hunk's first
//! line; a row for each of its lines. Then, when lines were left out,
//! a row that says how many. Where each run of rows starts is worked
//! out once, when the diff comes, so a row is found without making the
//! rows before it, and a line's text is made fit to show only when its
//! row is asked for. A card's rows are its diff's, with a header
//! above, a gap below, and its section's name above the section's
//! first card.

use flux_changes::diff::{Body, FileDiff, Hunk, Kind, Line, Span};
use flux_changes::numstat::Lines;
use flux_changes::status::Letter;
use flux_git::Count;
use flux_renderer::{ChangeMark, ColumnRow, LineKind};
use flux_types::cells::char_cells;

use super::build::{Card, CardDiff};
use super::words;

/// Tabs stop every eight cells, as in the terminal and in `git diff`.
const TAB_STOP: usize = 8;

/// A column of line numbers is never narrower than this.
pub(super) const FEWEST_DIGITS: usize = 3;

/// A diff, and where each run of its rows starts.
#[derive(Debug)]
pub(super) struct DiffRows {
    diff: FileDiff,
    /// In order of their first rows.
    runs: Vec<Run>,
    rows: usize,
    /// Lines of hunks kept, in all its parts.
    kept: usize,
    /// The largest line number of any line kept, old or new.
    widest: usize,
}

/// A run of a diff's rows: its first row, and what it shows.
#[derive(Clone, Copy, Debug)]
struct Run {
    first: usize,
    what: What,
}

/// What a run of rows shows.
#[derive(Clone, Copy, Debug)]
enum What {
    /// One row: this many lines of the new file, which did not change,
    /// skipped before a hunk.
    Fold(usize),
    /// The first line of the hunk at `hunk` of the part at `part`, then
    /// a row for each of its lines.
    Hunk { part: usize, hunk: usize },
    /// One row: this many lines left out.
    More(usize),
}

impl DiffRows {
    /// The rows of `diff`, found but not made.
    pub(super) fn new(diff: FileDiff) -> Self {
        let mut runs = Vec::new();
        let (mut rows, mut kept, mut widest) = (0, 0, 0);
        for (part_at, part) in diff.parts.iter().enumerate() {
            let hunks = match &part.body {
                Body::Hunks(hunks) => hunks,
                Body::Nothing | Body::Binary => continue,
            };
            // The first line of the new file not yet shown or folded.
            let mut next = 1;
            for (hunk_at, hunk) in hunks.iter().enumerate() {
                let skipped = first_line(hunk.new).saturating_sub(next);
                if skipped > 0 {
                    runs.push(Run {
                        first: rows,
                        what: What::Fold(skipped),
                    });
                    rows += 1;
                }
                runs.push(Run {
                    first: rows,
                    what: What::Hunk {
                        part: part_at,
                        hunk: hunk_at,
                    },
                });
                rows += 1 + hunk.lines.len();
                kept += hunk.lines.len();
                widest = widest.max(widest_in(hunk));
                next = line_after(hunk.new);
            }
        }
        if diff.left_out > 0 {
            runs.push(Run {
                first: rows,
                what: What::More(diff.left_out),
            });
            rows += 1;
        }
        Self {
            diff,
            runs,
            rows,
            kept,
            widest,
        }
    }

    /// How many rows it has.
    pub(super) const fn rows(&self) -> usize {
        self.rows
    }

    /// How many lines of hunks it keeps.
    pub(super) const fn kept_lines(&self) -> usize {
        self.kept
    }

    /// Lines added and removed, in all the hunks git printed.
    pub(super) const fn counts(&self) -> (usize, usize) {
        (self.diff.added, self.diff.removed)
    }

    /// How many digits its widest line number takes, three at least.
    pub(super) fn digits(&self) -> usize {
        self.widest.to_string().len().max(FEWEST_DIGITS)
    }

    /// Its row at `at`, as a row of card `card`; none past its last.
    /// Only this row is made.
    pub(super) fn row(&self, at: usize, card: usize) -> Option<ColumnRow> {
        let run = self
            .runs
            .partition_point(|run| run.first <= at)
            .checked_sub(1)
            .and_then(|found| self.runs.get(found))?;
        let into = at - run.first;
        match run.what {
            What::Fold(hidden) => (into == 0).then_some(ColumnRow::Fold { card, hidden }),
            What::More(left_out) => (into == 0).then_some(ColumnRow::More { card, left_out }),
            What::Hunk { part, hunk } => {
                let hunk = self.hunk(part, hunk)?;
                match into.checked_sub(1) {
                    None => Some(ColumnRow::Hunk {
                        card,
                        text: hunk_text(hunk),
                    }),
                    Some(line) => hunk.lines.get(line).map(|line| line_row(line, card, at)),
                }
            }
        }
    }

    /// What the card's header says of this diff, when its parts have
    /// no lines to show, or git's output was cut where nothing counts
    /// it: `binary`, `mode 100644 → 100755`, `no lines`, `no change
    /// now`, `cut`, joined by ` · `.
    pub(super) fn note(&self) -> Option<String> {
        let mut words = Vec::new();
        if self.diff.parts.is_empty() {
            words.push("no change now".to_owned());
        }
        for part in &self.diff.parts {
            match (&part.body, part.mode) {
                (Body::Hunks(_), _) => {}
                (Body::Binary, _) => words.push("binary".to_owned()),
                (Body::Nothing, Some((old, new))) => {
                    words.push(format!("mode {:o} → {:o}", old.0, new.0));
                }
                (Body::Nothing, None) => words.push("no lines".to_owned()),
            }
        }
        if self.diff.cut && self.diff.left_out == 0 {
            words.push("cut".to_owned());
        }
        (!words.is_empty()).then(|| words.join(" · "))
    }

    /// The hunk at `hunk` of the part at `part`, which a run names: one
    /// not there is a bug, logged.
    fn hunk(&self, part: usize, hunk: usize) -> Option<&Hunk> {
        let found = match self.diff.parts.get(part).map(|part| &part.body) {
            Some(Body::Hunks(hunks)) => hunks.get(hunk),
            Some(Body::Nothing | Body::Binary) | None => None,
        };
        if found.is_none() {
            log::error!(
                "changes column: a run of rows names hunk {hunk} of part {part}, which the diff has not"
            );
        }
        found
    }
}

impl Card {
    /// The rows of its diff it shows: none when folded or not known.
    pub(super) const fn body_rows(&self) -> usize {
        match self.known() {
            Some(diff) if !self.folded => diff.rows(),
            Some(_) | None => 0,
        }
    }

    /// All its rows: a group row when it opens its section, its header,
    /// its body, its gap. Never fewer than two.
    pub(super) fn rows(&self) -> usize {
        self.header_row() + 1 + self.body_rows() + 1
    }

    /// Which of its rows is its header: 1 after a group row, else 0.
    pub(super) fn header_row(&self) -> usize {
        usize::from(self.group.is_some())
    }

    /// The path in its header: `old → new` for a rename or a copy.
    pub(super) fn path(&self) -> String {
        match &self.entry.from {
            Some(from) => format!("{} → {}", from.shown(), self.entry.path.shown()),
            None => self.entry.path.shown(),
        }
    }

    /// Lines added and removed: its diff's, or git's count before it.
    pub(super) const fn counts(&self) -> (usize, usize) {
        if let Some(diff) = self.known() {
            return diff.counts();
        }
        match self.count {
            Count::Lines(Lines::Text { added, removed }) => (added, removed),
            Count::Lines(Lines::Binary) | Count::Uncounted | Count::Missing => (0, 0),
        }
    }

    /// The word after its path: why it shows no lines, or that they
    /// are being read.
    pub(super) fn note(&self) -> Option<String> {
        if let Some(diff) = self.known() {
            return diff.note();
        }
        match &self.body {
            CardDiff::Submodule => Some("submodule".to_owned()),
            CardDiff::Failed(error) => Some(error.clone()),
            CardDiff::NotAsked { .. } | CardDiff::Asking { .. } | CardDiff::Shown(_) => {
                if matches!(self.count, Count::Lines(Lines::Binary)) {
                    Some("binary".to_owned())
                } else {
                    (!self.folded).then(|| words::READING.to_owned())
                }
            }
        }
    }

    /// Its row at `at`, from its first: its section's group row when it
    /// opens its section, its header, its diff's rows when open, its
    /// gap. `number` is the card's number in the view, which a row
    /// hands back when pressed. Only this row is made.
    pub(super) fn row(&self, at: usize, number: usize, selected: bool) -> Option<ColumnRow> {
        let row = match (self.group, at.checked_sub(self.header_row())) {
            (Some(count), None) => Some(ColumnRow::Group {
                name: words::section_name(self.key.section).to_owned(),
                count,
            }),
            (_, Some(0)) => Some(self.header(number, selected)),
            (_, Some(below)) => {
                let body = below - 1;
                if body < self.body_rows() {
                    self.known().and_then(|diff| diff.row(body, number))
                } else {
                    (body == self.body_rows()).then_some(ColumnRow::Gap)
                }
            }
            (None, None) => None,
        };
        if row.is_none() {
            log::error!(
                "changes column: row {at} of the card of {} was asked, and it has {}",
                self.path(),
                self.rows()
            );
        }
        row
    }

    fn header(&self, number: usize, selected: bool) -> ColumnRow {
        let (added, removed) = self.counts();
        ColumnRow::Header {
            card: number,
            path: self.path(),
            mark: self.mark,
            added,
            removed,
            collapsed: self.folded,
            selected,
            note: self.note(),
        }
    }
}

/// The first line of the new file a hunk shows. A hunk with no lines
/// there stands after its `start`. Numbers stop at the largest, as
/// git's never reach it.
const fn first_line(new: Span) -> usize {
    if new.count == 0 {
        new.start.saturating_add(1)
    } else {
        new.start
    }
}

/// The first line of the new file after a hunk.
const fn line_after(new: Span) -> usize {
    if new.count == 0 {
        new.start.saturating_add(1)
    } else {
        new.start.saturating_add(new.count)
    }
}

/// The largest line number in `hunk`, old or new.
fn widest_in(hunk: &Hunk) -> usize {
    hunk.lines
        .iter()
        .flat_map(|line| line.old.into_iter().chain(line.new))
        .fold(0, usize::max)
}

/// `@@ -1,4 +1,5 @@ fn main`.
fn hunk_text(hunk: &Hunk) -> String {
    let (old, new) = (hunk.old, hunk.new);
    let spans = format!(
        "@@ -{},{} +{},{} @@",
        old.start, old.count, new.start, new.count
    );
    if hunk.function.is_empty() {
        spans
    } else {
        format!("{spans} {}", shown(&hunk.function))
    }
}

/// A line of a hunk as the row at `at` of card `card`. A line git
/// printed longer than Flux keeps ends in ` …`.
fn line_row(line: &Line, card: usize, at: usize) -> ColumnRow {
    let mut text = shown(&line.text);
    if line.cut {
        text.push_str(" …");
    }
    ColumnRow::Line {
        card,
        row: at,
        kind: kind_of(line.kind),
        old: line.old,
        new: line.new,
        text,
        no_newline: line.no_newline,
    }
}

/// `text` fit to show on one row: each tab spaces to the next stop of
/// eight cells, counted with the grid's widths, and any other control
/// character U+FFFD. A long line is left whole for the renderer to cut.
pub(super) fn shown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cells = 0;
    for character in text.chars() {
        if character == '\t' {
            let spaces = TAB_STOP - cells % TAB_STOP;
            out.extend(std::iter::repeat_n(' ', spaces));
            cells += spaces;
        } else if character.is_control() {
            out.push('\u{fffd}');
            cells += 1;
        } else {
            out.push(character);
            cells += char_cells(character);
        }
    }
    out
}

/// A file's mark from what happened to it on one side.
pub(super) const fn mark(letter: Letter) -> ChangeMark {
    match letter {
        Letter::Modified => ChangeMark::Modified,
        Letter::TypeChanged => ChangeMark::TypeChanged,
        Letter::Added => ChangeMark::Added,
        Letter::Deleted => ChangeMark::Deleted,
        Letter::Renamed => ChangeMark::Renamed,
        Letter::Copied => ChangeMark::Copied,
    }
}

const fn kind_of(kind: Kind) -> LineKind {
    match kind {
        Kind::Context => LineKind::Context,
        Kind::Added => LineKind::Added,
        Kind::Removed => LineKind::Removed,
    }
}
