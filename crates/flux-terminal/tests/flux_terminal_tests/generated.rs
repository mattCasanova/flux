use flux_cells::Row;
use flux_math::GridSize;
use flux_paneframe::PaneFrame;
use flux_screenbuffer::ScreenBuffer;
use flux_terminal::Terminal;
use flux_testlog::logged;

use crate::helpers::{Dice, setup};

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
// The runs are short enough that the second screen loses no row to
// its bound, which it says itself.

const SEEDS: u64 = 300;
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

const END_OF_LINE: &[u8] = b".\r\n";

// A piece of what a program writes: letters, spaces inside a line,
// wide characters, tabs, a color now and then, and line ends. A line
// is never ended on a blank: that case is the library's own, and
// has a test to itself below.
fn written(dice: &mut Dice) -> String {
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

fn any_size(dice: &mut Dice) -> GridSize {
    GridSize {
        columns: u16::try_from(2 + dice.roll(WIDEST - 1)).expect("a small width"),
        rows: u16::try_from(1 + dice.roll(TALLEST)).expect("a small height"),
    }
}

#[derive(Debug)]
struct Pair {
    lifts: Terminal,
    never_lifted: ScreenBuffer,
    size: GridSize,
}

impl Pair {
    fn new(size: GridSize) -> Self {
        Self {
            lifts: Terminal::new(size, setup()),
            never_lifted: ScreenBuffer::new(size),
            size,
        }
    }

    fn write(&mut self, bytes: &[u8]) {
        let _answers = self.lifts.feed(bytes);
        let mut feed = self.never_lifted.feed(bytes);
        while feed.step().is_some() {}
    }

    fn resize(&mut self, size: GridSize) {
        self.size = size;
        self.lifts.resize(size);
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

    fn frame(&mut self) -> PaneFrame {
        // A size told twice is no change, so a take may give none.
        let _answers = self.lifts.feed(b"\x1b[m");
        self.lifts.latest().frame.expect("a frame after a feed")
    }

    // Both made tall, and held to show the same rows and the same
    // cursor. Gives those rows, down to the cursor's.
    fn made_tall_are_alike(&mut self, said: &str) -> Vec<Row> {
        self.resize(GridSize {
            columns: self.size.columns,
            rows: TALL,
        });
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
// held to be the foot of that same column.
fn run(seed: u64) {
    let mut dice = Dice::new(seed);
    let mut pair = Pair::new(any_size(&mut dice));
    let mut steps = Vec::new();
    for _ in 0..=dice.roll(14) {
        if dice.roll(3) == 0 {
            let size = any_size(&mut dice);
            if pair.would_join_the_cursors_row_above_the_screen(size) {
                pair.write(END_OF_LINE);
                steps.push("(the line ended)".to_owned());
            }
            pair.resize(size);
            steps.push(format!("{}x{}", size.columns, size.rows));
        } else {
            let text = written(&mut dice);
            pair.write(text.as_bytes());
            steps.push(format!("{text:?}"));
        }
    }
    // The cursor on a row of its own, under everything written.
    pair.write(END_OF_LINE);
    let said = format!("seed {seed}: {}", steps.join(" "));
    let before = pair.frame();
    let size = pair.size;
    let column = pair.made_tall_are_alike(&said);
    let rows = usize::from(size.rows);
    let foot: Vec<Row> = column
        .iter()
        .skip(column.len().saturating_sub(rows))
        .cloned()
        .collect();
    let shown: Vec<Row> = before.rows().iter().take(foot.len()).cloned().collect();
    assert_eq!(shown, foot, "{said}: the frame at {size:?}");
    assert_eq!(before.rows().len(), rows, "{said}");
}

#[test]
fn the_lines_kept_and_wrapped_are_the_rows_a_screen_that_kept_its_own_shows() {
    let ((), lines) = logged(|| {
        for seed in 0..SEEDS {
            run(seed);
        }
    });
    let errors: Vec<_> = lines
        .iter()
        .filter(|(level, _)| *level <= log::Level::Warn)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}
