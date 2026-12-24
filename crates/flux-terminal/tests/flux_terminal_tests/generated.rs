use flux_cells::{Row, is_whole};
use flux_math::{GridSize, RowPart, RowsUp};
use flux_paneframe::PaneFrame;
use flux_screenbuffer::ScreenBuffer;
use flux_terminal::Terminal;
use flux_testlog::logged;

use crate::helpers::{Dice, setup};
use crate::strips::heights;

// The proof that the lines Flux keeps are the rows a terminal that
// kept its own would show. A program writes anything of text, and
// between its writes the screen changes width and height. One
// terminal lifts, as every pane's does. A second screen is fed the
// same bytes and told the same sizes, and nobody lifts from it: its
// library keeps its rows above it and wraps them again itself.
//
// At the end both are made tall enough for everything. The screen
// nobody lifted from takes all its rows back, so its rows are the
// whole of what was written. The terminal's frame is then its whole
// column: every line kept, wrapped at that width, the rows that
// wait, and its screen. The two are held to be the same rows, and
// the two cursors the same place.
//
// On the way, at each write and each new size, the terminal's view
// is scrolled to anywhere in its column, a quarter of a row at a
// time, in a pane any quarters of a row taller than its rows, and its
// frame held to the same rows of the second screen's
// column: what that screen keeps above it, and its own rows. A view
// left scrolled is held to the same rows of that column after the
// next write, as a view scrolled up stays on its lines.
//
// The runs are short enough that the second screen loses no row to
// its bound, which it says itself.

pub(crate) const SEEDS: u64 = 300;
// More rows than any run writes at any width.
const TALL: u16 = 800;
// A wide character, in no color: one written in a color at a row's
// edge is the library's own case, and has a test to itself.
const WIDE: &str = "\x1b[m\u{6f22}";
// Looks that set no background: a row that comes in at a screen's
// foot takes the background of the moment, and which rows come in
// there is the one thing the two screens do not share (a test to
// itself, below).
const LOOKS: [&str; 5] = ["\x1b[31m", "\x1b[1;32m", "\x1b[3m", "\x1b[7m", "\x1b[m"];
// The fewest columns a screen has is two.
const WIDEST: usize = 40;
const TALLEST: usize = 12;

pub(crate) const END_OF_LINE: &[u8] = b".\r\n";

// A piece of what a program writes: letters, spaces inside a line,
// wide characters, tabs, a color now and then, and line ends. A line
// is never ended on a blank: that case is the library's own, and
// has a test to itself below.
pub(crate) fn written(dice: &mut Dice) -> String {
    let mut text = String::new();
    for _ in 0..dice.roll(50) {
        match dice.roll(24) {
            0..=1 => text.push_str(".\r\n"),
            2..=4 => text.push_str(WIDE),
            5..=6 => text.push(' '),
            7 => text.push('\t'),
            8 => text.push_str(LOOKS[dice.roll(LOOKS.len())]),
            9 => {
                // A long line, of more rows than most screens here.
                for _ in 0..dice.roll(120) {
                    text.push_str(if dice.roll(7) == 0 { WIDE } else { "w" });
                }
            }
            other => text.push(char::from(b'a' + u8::try_from(other).expect("under 24"))),
        }
    }
    text
}

pub(crate) fn any_size(dice: &mut Dice) -> GridSize {
    GridSize {
        columns: u16::try_from(2 + dice.roll(WIDEST - 1)).expect("a small width"),
        rows: u16::try_from(1 + dice.roll(TALLEST)).expect("a small height"),
    }
}

// Where a view's top is in a column: so many quarters of a row
// down from the column's first.
const QUARTERS: usize = 4;
const SCROLLS: u64 = 0x5c50_11ed;
const CUTS: u64 = 0x0c07_0c07;
const ROOMS: u64 = 0x0400_3a11;

#[derive(Debug)]
struct Pair {
    lifts: Terminal,
    never_lifted: ScreenBuffer,
    size: GridSize,
    // How much taller than its rows the pane is, in quarters of a row.
    over: usize,
    // Where the terminal's view was scrolled to, in quarters of a
    // row from the top of its column, and none at rest.
    scrolled: Option<usize>,
    shown: Option<PaneFrame>,
}

impl Pair {
    fn new(size: GridSize) -> Self {
        Self {
            lifts: Terminal::new(size, setup()),
            never_lifted: ScreenBuffer::new(size),
            size,
            over: 0,
            scrolled: None,
            shown: None,
        }
    }

    // All the second screen has, as one column, and which row of it
    // its cursor is on: the rows it keeps above it, and its own
    // down to the lower of its cursor's row and its last row with
    // anything on it.
    fn their_column(&self) -> (Vec<Row>, usize) {
        let mut column = self.never_lifted.above(usize::MAX);
        let above = column.len();
        let rows = self.never_lifted.rows();
        let cursor = usize::from(self.never_lifted.cursor().row());
        let written = rows
            .iter()
            .rposition(|row| !row.cells().is_empty())
            .map_or(0, |last| last + 1);
        column.extend(rows.into_iter().take(written.max(cursor + 1)));
        (column, above + cursor)
    }

    // How tall the pane is, in quarters of a row.
    fn room(&self) -> usize {
        usize::from(self.size.rows) * QUARTERS + self.over
    }

    // Where a view at rest has its top in a column, in quarters.
    fn rest_of(&self, column: &[Row]) -> usize {
        (column.len() * QUARTERS).saturating_sub(self.room())
    }

    // The view is scrolled to anywhere in the column, and past its
    // rest now and then, from wherever it is.
    fn scroll(&mut self, dice: &mut Dice) {
        let (column, _) = self.their_column();
        let rest = self.rest_of(&column);
        let from = self.scrolled.unwrap_or(rest);
        let to = dice.roll(rest + 2 * QUARTERS);
        let quarters = |place: usize| f32::from(u16::try_from(place).expect("a short column"));
        let up = (quarters(from) - quarters(to)) / quarters(QUARTERS);
        self.lifts.scroll(RowsUp::new(up));
        self.scrolled = (to < rest).then_some(to);
    }

    fn rest(&mut self) {
        self.lifts.rest();
        self.scrolled = None;
    }

    // The terminal's frame is held to the second screen's column
    // from where the view is: at rest its foot, and scrolled the
    // rows from the place scrolled to, as many as cover the pane.
    fn view_is_alike(&mut self, said: &str) {
        let (column, cursor_at) = self.their_column();
        let pane = self.room().div_ceil(QUARTERS);
        let at = self.scrolled.unwrap_or_else(|| self.rest_of(&column));
        let (top, part) = (at / QUARTERS, at % QUARTERS);
        let most = (part + self.room()).div_ceil(QUARTERS);
        let mut rows: Vec<Row> = column.iter().skip(top).take(most).cloned().collect();
        if rows.len() < pane {
            rows.resize_with(pane, Row::default);
        }
        let off = f32::from(u8::try_from(part).expect("under four")) / 4.0;
        let cursor = cursor_at
            .checked_sub(top)
            .filter(|row| *row < most)
            .map(|row| {
                self.never_lifted
                    .cursor()
                    .on_row(u16::try_from(row).expect("a row of a pane"))
            });
        let frame = self.frame();
        let size = self.size;
        assert_eq!(frame.rows(), rows, "{said}: at {at} quarters, {size:?}");
        assert_eq!(frame.scrolled_off(), RowPart::new(off), "{said}");
        assert_eq!(frame.cursor(), cursor, "{said}: at {at} quarters");
    }

    fn write(&mut self, bytes: &[u8]) {
        let _answers = self.lifts.feed(bytes);
        let mut feed = self.never_lifted.feed(bytes);
        while feed.step().is_some() {}
    }

    // A wide character, and then its second cell erased, with the
    // cursor put back after it. Not where it met the screen's edge:
    // the cursor is then on the second cell and not after it.
    // Whether one was cut.
    fn write_a_cut_character(&mut self) -> bool {
        self.write(WIDE.as_bytes());
        let cursor = self.never_lifted.cursor();
        let row = &self.never_lifted.rows()[usize::from(cursor.row())];
        let from = usize::from(cursor.column()).checked_sub(2);
        let after_it = from
            .and_then(|from| row.cells().get(from..))
            .is_some_and(is_whole);
        if after_it {
            self.write(b"\x1b[D\x1b[X\x1b[C");
        }
        after_it
    }

    fn resize(&mut self, size: GridSize, over: usize) {
        self.size = size;
        self.over = over;
        let quarters = f32::from(u8::try_from(over).expect("under four"));
        self.lifts
            .resize_in_pane(size, heights(quarters / 4.0, 0.0));
        let past = self.never_lifted.resize(size);
        assert_eq!(past, [], "the run is too long: the second screen lost rows");
    }

    // Whether a new size would be the library's own case, which has
    // a test to itself (`library.rs`): a wider screen joins the
    // cursor's row to the row before it, and the library's cursor
    // does not follow it above the screen's first row. So it is the
    // case only where the cursor's row goes on from the row before,
    // the screen is made wider, and the cursor's row is the first
    // once the rows are told: it was the first and no rows are
    // added, or one row is left.
    fn would_join_the_cursors_row_above_the_screen(&self, new: GridSize) -> bool {
        let row = usize::from(self.never_lifted.cursor().row());
        let before = match row.checked_sub(1) {
            Some(before) => self.never_lifted.rows().get(before).cloned(),
            None => self.never_lifted.above(1).pop(),
        };
        let goes_on = before.is_some_and(|before| before.wraps());
        let first = new.rows == 1 || (row == 0 && new.rows <= self.size.rows);
        goes_on && first && new.columns > self.size.columns
    }

    // What the terminal shows now: the frame of this take, and the
    // last one given where this take has none, as nothing changed
    // since. Nothing is fed to have a frame: what would be fed to
    // one screen and not the other would tell them apart.
    fn frame(&mut self) -> PaneFrame {
        if let Some(frame) = self.lifts.latest().frame {
            self.shown = Some(frame);
        }
        self.shown
            .clone()
            .expect("a terminal's first take gives a frame")
    }

    // Both made tall, and held to show the same rows and the same
    // cursor. Gives those rows, down to the cursor's.
    fn made_tall_are_alike(&mut self, said: &str) -> Vec<Row> {
        let tall = GridSize {
            columns: self.size.columns,
            rows: TALL,
        };
        self.resize(tall, 0);
        assert_eq!(self.never_lifted.lost(), 0, "{said}: the run is too long");
        assert_eq!(
            self.never_lifted.above(1),
            [],
            "{said}: the run is too long: not all of it is on the tall screen"
        );
        let frame = self.frame();
        let theirs = self.never_lifted.rows();
        let cursor = self.never_lifted.cursor();
        let column = usize::from(cursor.row()) + 1;
        for (row, (drawn, kept)) in frame.rows().iter().zip(&theirs).enumerate() {
            assert_eq!(drawn, kept, "{said}: row {row} of {column}");
        }
        assert_eq!(frame.rows().len(), theirs.len(), "{said}");
        assert_eq!(frame.cursor(), Some(cursor), "{said}");
        theirs.into_iter().take(column).collect()
    }
}

// One run of the dice: writes and new sizes, and then both screens
// made tall. Before that the terminal's frame at its last size is
// held to be the foot of that same column. Gives how many wide
// characters it cut, which is none where it was not asked to.
fn run(seed: u64, cuts: bool) -> usize {
    let mut dice = Dice::new(seed);
    // The view is scrolled by dice of its own, so what is written
    // and the sizes are the same run with it or without.
    let mut scrolls = Dice::new(seed ^ SCROLLS);
    let mut cutting = Dice::new(seed ^ CUTS);
    let mut rooms = Dice::new(seed ^ ROOMS);
    let mut cut = 0;
    let mut pair = Pair::new(any_size(&mut dice));
    let mut steps = Vec::new();
    for _ in 0..=dice.roll(14) {
        if dice.roll(3) == 0 {
            let size = any_size(&mut dice);
            if pair.would_join_the_cursors_row_above_the_screen(size) {
                pair.write(END_OF_LINE);
                steps.push("(the line ended)".to_owned());
            }
            pair.resize(size, rooms.roll(QUARTERS));
            steps.push(format!(
                "{}x{} and {}/4",
                size.columns, size.rows, pair.over
            ));
            // Where a view is after a new width has tests of its
            // own: here it is put at rest.
            pair.rest();
        } else {
            let text = written(&mut dice);
            pair.write(text.as_bytes());
            steps.push(format!("{text:?}"));
            // With a letter after it: one that ends its line is the
            // library's own case (`library.rs`).
            if cuts && cutting.roll(2) == 0 && pair.write_a_cut_character() {
                pair.write(b"c");
                cut += 1;
                steps.push("(one cut, and a c)".to_owned());
            }
        }
        pair.view_is_alike(&steps.join(" "));
        if scrolls.roll(2) == 0 {
            pair.scroll(&mut scrolls);
            steps.push(format!("(scrolled to {:?})", pair.scrolled));
            pair.view_is_alike(&steps.join(" "));
        }
    }
    pair.rest();
    // The cursor on a row of its own, under everything written.
    pair.write(END_OF_LINE);
    let said = format!("seed {seed}: {}", steps.join(" "));
    let before = pair.frame();
    let (size, room) = (pair.size, pair.room());
    let column = pair.made_tall_are_alike(&said);
    let rows = room.div_ceil(QUARTERS);
    let foot: Vec<Row> = column
        .iter()
        .skip(column.len().saturating_sub(rows))
        .cloned()
        .collect();
    let shown: Vec<Row> = before.rows().iter().take(foot.len()).cloned().collect();
    assert_eq!(shown, foot, "{said}: the frame at {size:?}");
    assert_eq!(before.rows().len(), rows, "{said}");
    cut
}

fn every_seed(cuts: bool) -> usize {
    let (cut, lines) = logged(|| (0..SEEDS).map(|seed| run(seed, cuts)).sum());
    let errors: Vec<_> = lines
        .iter()
        .filter(|(level, _)| *level <= log::Level::Warn)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    cut
}

#[test]
fn the_lines_kept_and_wrapped_are_the_rows_a_screen_that_kept_its_own_shows() {
    assert_eq!(every_seed(false), 0);
}

#[test]
fn so_they_are_with_wide_characters_cut_among_them() {
    let cut = every_seed(true);
    assert!(cut > 300, "{cut} cut");
}
