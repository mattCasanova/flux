use std::collections::VecDeque;

use flux_cells::{CellKind, Row};
use flux_math::GridSize;
use flux_screenbuffer::{Happened, Screen, ScreenBuffer};

use crate::helpers::{as_rows, happened, text};
use crate::lifting::{Cut, Dice, MARK, column, cut_at_mark, one_more_wait};

// Two proofs with dice of fixed seeds.
//
// The first is that a lift at a mark takes what it should, leaves
// what it should and harms nothing. A program writes anything, and
// is cut at random by the two lifts. A second screen is fed the same
// and is never lifted from. At a cut its rows, the ones above it and
// its own, are read down to the same place, and the rows lifted are
// held to them, cell for cell. Then it is brought to where the
// lifted one must be by what a program can write and by nothing of
// Flux's: a scroll of the whole screen, an erase of what is above it
// and a move of the cursor, or an erase of it all. After each thing
// written, each cut and each new size, the rows that wait, the rows
// on the screen, the cursor and the modes of the two are the same.
// Left out, each with a test to itself (`lift_at_mark.rs`): a wrap
// still owed at a cut, a cursor saved before a cut and taken back
// after it, and origin mode.
//
// The second is that each character written is in one place, in
// order, with no second screen to ask: below.

// A background, so that rows come in at the foot in it.
const RED: &str = "\x1b[41m";
const WIDE: char = '\u{6f22}';
const SEEDS: u64 = 600;
const PLAIN: &str = "\x1b[m";
// The region that is the whole screen.
const WHOLE: &str = "\x1b[r";
const LOOKS: [&str; 6] = [
    PLAIN,
    "\x1b[31m",
    "\x1b[1;32m",
    "\x1b[7m",
    "\x1b[44m",
    "\x1b[3;45m",
];

fn number(dice: &mut Dice, sides: usize) -> u16 {
    u16::try_from(dice.roll(sides)).expect("a small number")
}

fn any_size(dice: &mut Dice, widest: usize, tallest: usize) -> GridSize {
    GridSize {
        columns: 2 + number(dice, widest - 1),
        rows: 1 + number(dice, tallest),
    }
}

// What a program has set that the second screen's way to the same
// place undoes, and which is set again.
struct Program {
    look: &'static str,
    region: String,
}

impl Program {
    // One thing a program writes. What it saves of its cursor it
    // takes back in the same breath.
    fn write(&mut self, dice: &mut Dice, size: GridSize) -> String {
        let (columns, rows) = (usize::from(size.columns), usize::from(size.rows));
        match dice.roll(24) {
            0..=6 => words(dice, 30),
            7..=8 => words(dice, 3 * columns),
            9..=11 => "\r\n".repeat(some(dice, 3)),
            12 => "\t".repeat(some(dice, 3)),
            13 => {
                self.look = LOOKS[dice.roll(LOOKS.len())];
                format!("{PLAIN}{}", self.look)
            }
            14 => format!("\x1b[{}A\r", some(dice, rows)),
            15 => {
                let way = ["A", "B", "C", "D"][dice.roll(4)];
                format!("\x1b[{}{way}", some(dice, 6))
            }
            16 => format!("\x1b[{};{}H", some(dice, rows), some(dice, columns)),
            17 => ["\x1b[K", "\x1b[1K", "\x1b[J", "\x1b[1J", "\x1b[X"][dice.roll(5)].to_owned(),
            // With something on the screen: the library's erase of
            // an empty one moves a blank row or none by whether one
            // waits above.
            18 => ".\x1b[2J".to_owned(),
            19 => {
                let top = some(dice, rows);
                let foot = some(dice, rows);
                self.region = if top < foot {
                    format!("\x1b[{top};{foot}r")
                } else {
                    WHOLE.to_owned()
                };
                self.region.clone()
            }
            20 => {
                let what = ["S", "T", "L", "M", "P", "@"][dice.roll(6)];
                format!("\x1b[{}{what}", some(dice, 4))
            }
            21 => format!("\x1b7\x1b[{};1H{}\x1b8", some(dice, rows), words(dice, 6)),
            22 => ["\x1b[3J", "\x1b[3g", "\x1bH", "\x1bM"][dice.roll(4)].to_owned(),
            _ => format!("\x1b[?2026h{}\r\n\x1b[?2026l", words(dice, 9)),
        }
    }

    // Brings the second screen to where a cut leaves the first. The
    // cursor is placed last: a region set puts it at the top left.
    fn cut(&self, screen: &mut ScreenBuffer, cut: Cut) {
        let cursor = screen.cursor();
        let (taken, column) = match cut {
            Cut::AboveCursor if cursor.row() == 0 => (String::new(), cursor.column() + 1),
            Cut::AboveCursor => (format!("\x1b[{}S", cursor.row()), cursor.column() + 1),
            Cut::All => (".\x1b[2J".to_owned(), 1),
        };
        let (region, look) = (&self.region, self.look);
        feed(
            screen,
            &format!("{WHOLE}{PLAIN}{taken}\x1b[3J{region}\x1b[1;{column}H{look}"),
        );
    }
}

// From one up to `most`.
fn some(dice: &mut Dice, most: usize) -> usize {
    1 + dice.roll(most)
}

fn words(dice: &mut Dice, most: usize) -> String {
    (0..=dice.roll(most))
        .map(|_| match dice.roll(9) {
            0..=1 => WIDE,
            2 => ' ',
            other => char::from(b'a' + u8::try_from(other).expect("under nine")),
        })
        .collect()
}

// Rows are said to wait before an erase of them too, so it is what
// the screen lost to its bound that says a run was too long.
fn feed(screen: &mut ScreenBuffer, bytes: &str) {
    let _told = happened(screen, bytes.as_bytes());
    assert_eq!(screen.lost(), 0, "the run is too long");
}

// What a cut is to give, read from the screen nobody lifts from.
fn owed(screen: &ScreenBuffer, cut: Cut) -> Vec<Row> {
    let waiting = screen.above(usize::MAX).len();
    let cursor = screen.cursor();
    let above = waiting + usize::from(cursor.row());
    let mut rows = screen.above(usize::MAX);
    rows.extend(screen.rows());
    let written = rows[waiting..]
        .iter()
        .rposition(|row| !row.cells().is_empty())
        .map_or(0, |last| waiting + last + 1);
    let count = match cut {
        Cut::AboveCursor => above,
        Cut::All if cursor.column() == 0 => above.max(written),
        Cut::All => (above + 1).max(written),
    };
    rows.truncate(count);
    if let Some(last) = rows.last_mut() {
        *last = Row::trimmed(last.cells());
    }
    rows
}

#[derive(Default)]
struct Came {
    above_cursor: usize,
    all: usize,
    in_a_line: usize,
    in_a_region: usize,
    with_rows_waiting: usize,
    with_rows_under: usize,
    on_the_alternate: usize,
    sizes: usize,
}

impl Came {
    // What a cut comes to, read before it is made.
    fn to(&mut self, cut: Cut, never: &ScreenBuffer, program: &Program) {
        if never.in_front() == Screen::Alternate {
            self.on_the_alternate += 1;
            return;
        }
        match cut {
            Cut::AboveCursor => self.above_cursor += 1,
            Cut::All => self.all += 1,
        }
        let rows = never.rows();
        let (above, under) = rows.split_at(usize::from(never.cursor().row()));
        self.in_a_line += usize::from(above.last().is_some_and(Row::wraps));
        self.with_rows_under += usize::from(under[1..].iter().any(|row| !row.cells().is_empty()));
        self.with_rows_waiting += usize::from(!never.above(1).is_empty());
        self.in_a_region += usize::from(program.region != WHOLE);
    }
}

struct Pair {
    lifted: ScreenBuffer,
    never: ScreenBuffer,
    size: GridSize,
    program: Program,
    // All that was done, for a failure to say.
    steps: String,
}

impl Pair {
    fn new(size: GridSize) -> Self {
        Self {
            lifted: ScreenBuffer::new(size),
            never: ScreenBuffer::new(size),
            size,
            program: Program {
                look: PLAIN,
                region: WHOLE.to_owned(),
            },
            steps: format!("{size:?}"),
        }
    }

    fn write(&mut self, bytes: &str) {
        self.steps = format!("{} {bytes:?}", self.steps);
        feed(&mut self.lifted, bytes);
        feed(&mut self.never, bytes);
    }

    fn cut(&mut self, cut: Cut, came: &mut Came) {
        // A wrap still owed is no thing a screen says, and a program
        // is owed one only by typing: it has a test to itself. Both
        // screens are moved out of it.
        if self.never.cursor().column() + 1 == self.size.columns {
            self.write("\x1b[D");
        }
        came.to(cut, &self.never, &self.program);
        self.steps = format!("{} ({cut:?})", self.steps);
        let given = cut_at_mark(&mut self.lifted, "", cut, "");
        if self.never.in_front() == Screen::Alternate {
            assert_eq!(given, None, "{}", self.steps);
        } else {
            assert_eq!(given, Some(owed(&self.never, cut)), "{}", self.steps);
            self.program.cut(&mut self.never, cut);
        }
    }

    // A new size sets the region back to the screen.
    fn resize(&mut self, size: GridSize) {
        self.steps = format!("{} {size:?}", self.steps);
        self.size = size;
        self.program.region = WHOLE.to_owned();
        assert_eq!(self.lifted.resize(size), []);
        assert_eq!(self.never.resize(size), []);
    }

    // Each screen has the look it was left with: the same one is set
    // on the one now in front.
    fn switch(&mut self) {
        let to = match self.never.in_front() {
            Screen::Main => 'h',
            Screen::Alternate => 'l',
        };
        self.write(&format!("\x1b[?1049{to}{PLAIN}{}", self.program.look));
    }

    fn are_alike(&self) {
        let (lifted, never, steps) = (&self.lifted, &self.never, &self.steps);
        assert_eq!(lifted.rows(), never.rows(), "{steps}: the screen");
        let (ours, theirs) = (lifted.above(usize::MAX), never.above(usize::MAX));
        assert_eq!(ours, theirs, "{steps}: above it");
        assert_eq!(lifted.cursor(), never.cursor(), "{steps}");
        assert_eq!(lifted.modes(), never.modes(), "{steps}");
        assert_eq!((lifted.lost(), never.lost()), (0, 0), "{steps}");
    }
}

fn run(seed: u64, came: &mut Came) {
    let mut dice = Dice::new(seed);
    let mut pair = Pair::new(any_size(&mut dice, 24, 9));
    for _ in 0_u8..40 {
        match dice.roll(36) {
            0..=8 => pair.cut(Cut::BOTH[dice.roll(2)], came),
            9..=11 => {
                pair.resize(any_size(&mut dice, 24, 9));
                came.sizes += 1;
            }
            12 => pair.switch(),
            _ => {
                let bytes = pair.program.write(&mut dice, pair.size);
                pair.write(&bytes);
            }
        }
        pair.are_alike();
    }
}

#[test]
fn a_cut_takes_the_rows_a_screen_never_lifted_from_has_there_and_leaves_what_it_has() {
    let mut came = Came::default();
    for seed in 0..SEEDS {
        run(seed, &mut came);
    }
    for (what, times) in [
        ("above the cursor", came.above_cursor),
        ("all", came.all),
        ("in the middle of a line", came.in_a_line),
        ("in a region", came.in_a_region),
        ("with rows waiting", came.with_rows_waiting),
        ("with rows under the cursor", came.with_rows_under),
        ("on the alternate screen", came.on_the_alternate),
        ("new sizes", came.sizes),
    ] {
        assert!(times > 100, "{what}: {times}");
    }
}

// Each character written is in what was lifted, in what waits or on
// the screen, once and in order, held to the text as it was written
// and to no other screen. The program writes on and never goes back,
// so nothing is written over: its lines are cut anywhere by the two
// lifts, lifted from as a terminal does (when rows are said to wait,
// after each feed, after each new size), and told new sizes.
//
// Two things are left out. Blanks, as a row is trimmed of those at
// its end: no text here has one. And a new size in the middle of a
// line with a wide character in it, as the library then may put the
// cursor on the line's last character and not after it, and what is
// written next goes over it (the test below): every other run has no
// wide character and has new sizes anywhere, and the rest end their
// line before each.
fn characters(rows: &[Row]) -> impl Iterator<Item = char> {
    rows.iter()
        .flat_map(Row::cells)
        .filter(|cell| matches!(cell.kind(), CellKind::Ordinary | CellKind::Wide))
        .map(|cell| cell.character())
        .filter(|one| *one != ' ')
}

struct Ledger {
    screen: ScreenBuffer,
    // What was written and not yet lifted.
    kept: VecDeque<char>,
    waits: usize,
}

impl Ledger {
    fn write(&mut self, piece: &str, cut: Option<Cut>, said: &str) {
        self.kept.extend(
            piece
                .replace(RED, "")
                .replace(PLAIN, "")
                .chars()
                .filter(|one| !one.is_control()),
        );
        let bytes = format!("{piece}{MARK}");
        let mut lifted = Vec::new();
        let mut waits = 0;
        let mut feed = self.screen.feed(bytes.as_bytes());
        while let Some(one) = feed.step() {
            let rows = match (one, cut) {
                (Happened::RowsWait | Happened::RowsGoNext, _) => {
                    one_more_wait(&mut waits, bytes.as_bytes());
                    as_rows(feed.lift())
                }
                (_, Some(cut)) => cut.lift(&mut feed).expect("the main screen is in front"),
                (_, None) => Vec::new(),
            };
            lifted.extend(rows);
        }
        drop(feed);
        self.waits += waits;
        lifted.extend(as_rows(self.screen.lift()));
        self.lifted(&lifted, said);
    }

    fn resize(&mut self, size: GridSize, said: &str) {
        let mut lifted = self.screen.resize(size);
        lifted.extend(as_rows(self.screen.lift()));
        self.lifted(&lifted, said);
    }

    // What was lifted is the start of what was not yet, and what
    // waits and what is on the screen are the rest.
    fn lifted(&mut self, rows: &[Row], said: &str) {
        let lifted: Vec<char> = characters(rows).collect();
        assert!(
            lifted.len() <= self.kept.len(),
            "{said}: more is lifted than was written"
        );
        let written: Vec<char> = self.kept.drain(..lifted.len()).collect();
        assert_same(&lifted, &written, &format!("{said}, lifted"));
        let there: Vec<char> = characters(&column(&self.screen)).collect();
        assert_same(
            &there,
            self.kept.make_contiguous(),
            &format!("{said}, there still"),
        );
        assert_eq!(self.screen.lost(), 0, "{said}");
    }
}

// By the first place the two differ, as both may be long.
fn assert_same(given: &[char], written: &[char], said: &str) {
    let differ = given
        .iter()
        .zip(written)
        .position(|(given, written)| given != written);
    assert_eq!(differ, None, "{said}");
    assert_eq!(given.len(), written.len(), "{said}");
}

fn piece(dice: &mut Dice, step: usize, wide: &str) -> String {
    let mut piece = format!("{step}:");
    // Now and then more rows than can wait.
    if dice.roll(40) == 0 {
        piece.push_str(&"z\r\n".repeat(dice.roll(4_000)));
    }
    let long = if dice.roll(12) == 0 { 6_000 } else { 60 };
    for _ in 0..dice.roll(long) {
        piece.push_str(match dice.roll(12) {
            0 => wide,
            1 => "\r\n",
            2 => "x",
            3 => RED,
            4 => PLAIN,
            5 => "y",
            _ => "z",
        });
    }
    piece
}

#[test]
fn each_character_written_is_in_one_place_and_in_order() {
    let mut waits = 0;
    for seed in 0..40 {
        let mut dice = Dice::new(seed);
        let has_wide = seed % 2 == 0;
        let mut ledger = Ledger {
            screen: ScreenBuffer::new(any_size(&mut dice, 60, 40)),
            kept: VecDeque::new(),
            waits: 0,
        };
        for step in 0..60 {
            let mut piece = piece(&mut dice, step, if has_wide { "\u{6f22}" } else { "w" });
            let new_size = (dice.roll(4) == 0).then(|| any_size(&mut dice, 60, 40));
            if has_wide && new_size.is_some() {
                piece.push_str("\r\n");
            }
            let said = format!("seed {seed}, step {step}");
            ledger.write(&piece, Cut::BOTH.get(dice.roll(3)).copied(), &said);
            if let Some(size) = new_size {
                ledger.resize(size, &format!("{said}, {size:?}"));
            }
        }
        waits += ledger.waits;
    }
    assert!(waits > 20, "{waits}");
}

// The library's own, on a screen nobody lifts from: the wide
// character does not fit the first row and goes to the next, a
// spacer in its place, and the cursor is not moved for the spacer.
#[test]
fn a_narrower_screen_may_put_the_cursor_on_the_last_character_of_a_line_with_a_wide_one() {
    let mut screen = ScreenBuffer::new(GridSize {
        columns: 20,
        rows: 3,
    });
    feed(&mut screen, &format!("abcd{WIDE}z"));
    assert_eq!(screen.cursor().column(), 7);
    drop(screen.resize(GridSize {
        columns: 5,
        rows: 3,
    }));
    assert_eq!(text(&screen)[0], format!("{WIDE} z"));
    assert_eq!(screen.cursor().column(), 2, "on the z, and not after it");
}
