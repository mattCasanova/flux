use std::mem;

use flux_cells::{CellKind, Row};
use flux_screenbuffer::{Happened, ScreenBuffer};

// Made-up chances that are the same at every run.
pub(crate) struct Dice(u64);

impl Dice {
    pub(crate) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    // A whole number from nought up to `sides`, and never `sides`.
    pub(crate) fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let sides = u64::try_from(sides).unwrap();
        usize::try_from((self.0 >> 33) % sides).unwrap()
    }
}

// `bytes` cut into parts of one byte to `longest`, by the dice.
pub(crate) fn split<'a>(bytes: &'a [u8], dice: &mut Dice, longest: usize) -> Vec<&'a [u8]> {
    let mut parts = Vec::new();
    let mut rest = bytes;
    while !rest.is_empty() {
        let (part, after) = rest.split_at((1 + dice.roll(longest)).min(rest.len()));
        parts.push(part);
        rest = after;
    }
    parts
}

// What a row holds, as text, and whether its line goes on.
pub(crate) fn said(row: &Row) -> (String, bool) {
    (
        row.cells().iter().map(|cell| cell.character()).collect(),
        row.wraps(),
    )
}

pub(crate) fn all_said(rows: &[Row]) -> Vec<(String, bool)> {
    rows.iter().map(said).collect()
}

// Rows joined into the lines they are rows of, as whoever keeps
// lines will join them: a row that wraps runs on into the next, and
// a spacer is no character of the line. A row with nothing on it is
// left out, as a scroll leaves such rows behind it.
#[derive(Default)]
pub(crate) struct Lines {
    whole: Vec<String>,
    unfinished: String,
}

impl Lines {
    pub(crate) fn of(rows: &[Row]) -> Vec<String> {
        let mut lines = Self::default();
        lines.add(rows);
        lines.whole()
    }

    pub(crate) fn add(&mut self, rows: &[Row]) {
        for row in rows {
            self.unfinished.extend(
                row.cells()
                    .iter()
                    .filter(|cell| matches!(cell.kind(), CellKind::Ordinary | CellKind::Wide))
                    .map(|cell| cell.character()),
            );
            if row.wraps() {
                continue;
            }
            let line = mem::take(&mut self.unfinished);
            if !line.is_empty() {
                self.whole.push(line);
            }
        }
    }

    pub(crate) fn whole(self) -> Vec<String> {
        assert_eq!(self.unfinished, "", "the last row lifted ends its line");
        self.whole
    }
}

// After each time rows are said to wait and are lifted, a byte at
// least is shown. A feed that says it more often than that is
// saying it for ever, as one would whose lift took nothing of what
// waits: it fails here, where it would else never end. Every loop
// of these tests that lifts as it steps counts by this.
pub(crate) fn one_more_wait(said: &mut usize, part: &[u8]) {
    *said += 1;
    assert!(
        *said <= 2 * part.len() + 2,
        "rows are said to wait {said} times in {} bytes",
        part.len()
    );
}

// Feeds each part, lifting each time rows are said to wait and at no
// other thing told, and once more after the last part: every row
// lifted, in the order given, and how many times rows waited.
pub(crate) fn lifted_when_told(screen: &mut ScreenBuffer, parts: &[&[u8]]) -> (Vec<Row>, usize) {
    let mut rows = Vec::new();
    let mut waits = 0;
    for part in parts {
        let mut said = 0;
        let mut feed = screen.feed(part);
        while let Some(happened) = feed.step() {
            if happened == Happened::RowsWait {
                one_more_wait(&mut said, part);
                rows.extend(feed.lift());
            }
        }
        waits += said;
    }
    rows.extend(screen.lift());
    (rows, waits)
}

// Feeds a byte at a time and lifts after each. So few rows ever
// wait that the library's bound is never near, and what comes out
// turns on no rule of the feed's: it is what the other ways of
// feeding are held to, every row of it, the blank ones among them.
pub(crate) fn lifted_at_every_byte(screen: &mut ScreenBuffer, bytes: &[u8]) -> Vec<Row> {
    let mut rows = Vec::new();
    for byte in bytes.chunks(1) {
        let mut feed = screen.feed(byte);
        while feed.step().is_some() {}
        drop(feed);
        rows.extend(screen.lift());
    }
    rows
}

// The same rows, said by the first place two lists differ: a
// failure that printed both would print megabytes.
pub(crate) fn assert_same_rows(given: &[Row], held_to: &[Row], what: &str) {
    let differ = given
        .iter()
        .zip(held_to)
        .position(|(given, held_to)| given != held_to);
    if let Some(at) = differ {
        let cut = |row: &Row| {
            let (text, wraps) = said(row);
            (text.chars().take(40).collect::<String>(), wraps)
        };
        panic!(
            "{what}: row {at} of {} came out as {:?} and is {:?} of {} lifted a byte at a time",
            given.len(),
            cut(&given[at]),
            cut(&held_to[at]),
            held_to.len()
        );
    }
    assert_eq!(given.len(), held_to.len(), "{what}: as many rows");
}

// Feeds the bytes with nothing lifted, as a caller that never lifts
// does, and gives how many times rows were said to wait.
pub(crate) fn fed_and_not_lifted(screen: &mut ScreenBuffer, bytes: &[u8]) -> usize {
    let mut waits = 0;
    let mut feed = screen.feed(bytes);
    while let Some(happened) = feed.step() {
        if happened == Happened::RowsWait {
            waits += 1;
        }
    }
    waits
}
