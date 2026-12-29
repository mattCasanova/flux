use flux_blocks::{BlockId, BlockPart, By, Line};
use flux_math::{GridSize, RowsDown, RowsUp};
use flux_paneframe::{Beside, Picking, Selecting, Spot};
use flux_terminal::Terminal;
use flux_testlog::logged_by;

use crate::blocks::said;
use crate::generated::{END_OF_LINE, any_size, written};
use crate::helpers::{Dice, setup, size};
use crate::input_box::with_a_box;
use crate::marks::{nonce, ours};

// The proof that when a terminal makes its lines is nothing anyone
// sees. Two terminals are made alike and have the same done to them:
// the same bytes in the same pieces, the same sizes, scrolls and
// selections. One has its blocks read after each of those, and to
// read them is to make every line there is to make
// (`Terminal::blocks`). The other's are read only where the dice say,
// so it may leave rows unmade above its screen for as long as it
// finds good.
//
// After each thing done the two takes are held equal, frame and facts
// and all, and so is the text selected, and what the newest blocks
// have to copy: a pane must show the rows that wait as it shows the
// lines kept. Where both are read their blocks are held equal, line
// for line, and the one read seldom is read twice: reading changes
// nothing that is read.
//
// Among what is written are a shell's marks, in their order and out
// of it, and all that takes the rows above a screen out of its
// reach: an erase of them, a reset, the alternate screen, a new size.
// Some runs keep few lines, so the oldest go, and some write more
// rows at once than a screen holds above it: in pieces of a kibibyte, and in pieces as long as a
// shell's output is read in. Some of those screens are wide, and a
// wide screen has fewer rows left above it (`ScreenBuffer::
// with_rows_waiting`): there a flood is more than may be left.

const SEEDS: u64 = 300;
const FLOODS: u64 = 40;
const LOOKS: u64 = 0x100c_5eed;
const SPLITS: u64 = 0x5911_7000;
// A read of a PTY gives no more.
const PIECE: usize = 1_024;
// And so much of a shell's output is fed at once.
const ONE_FEED: usize = 64 * 1_024;
// Fewer rows may be left above a screen so wide than a flood here has.
const WIDE: [u16; 3] = [600, 900, 1_500];
// On a wide screen a line of three rows would be kilobytes.
const LONGEST_ROW: usize = 40;
// More than a screen holds above it.
const MOST_ROWS: usize = 6_000;
// One in so many things done is followed by a read of both.
const READ_ONE_IN: usize = 9;
const LINES_KEPT: [usize; 4] = [10_000, 40, 3, 0];
const CLEAR: &str = "\x1b[H\x1b[2J";
const ERASE_ABOVE: &str = "\x1b[3J";
const RESET: &str = "\x1bc";
const TO_ALTERNATE: &str = "\x1b[?1049h";
const TO_MAIN: &str = "\x1b[?1049l";

type Read = Vec<(BlockId, String, Vec<Line>)>;

fn read(terminal: &mut Terminal) -> Read {
    terminal
        .blocks()
        .map(|block| (block.id(), said(&block), block.lines().cloned().collect()))
        .collect()
}

struct Two {
    often: Terminal,
    seldom: Terminal,
    size: GridSize,
    looks: Dice,
    splits: Dice,
    steps: Vec<String>,
    // The blocks there were when both were last read.
    known: Vec<BlockId>,
}

impl Two {
    fn new(seed: u64, dice: &mut Dice, flood: bool) -> Self {
        let mut size = any_size(dice);
        if flood && dice.roll(3) == 0 {
            size.columns = WIDE[dice.roll(WIDE.len())];
        }
        let kept = LINES_KEPT[dice.roll(LINES_KEPT.len())];
        let marked = dice.roll(3) > 0;
        let made = || {
            let setup = setup().with_scrollback_lines(kept);
            let setup = if marked {
                setup.with_nonce(nonce())
            } else {
                setup
            };
            Terminal::new(size, setup)
        };
        Self {
            often: made(),
            seldom: made(),
            size,
            looks: Dice::new(seed ^ LOOKS),
            splits: Dice::new(seed ^ SPLITS),
            steps: vec![format!(
                "seed {seed}, {size:?}, {kept} kept, marks {marked}"
            )],
            known: Vec::new(),
        }
    }

    // In two pieces, split anywhere, or in as many as a PTY gives it
    // in, or as many as a shell's output is fed in.
    fn write(&mut self, bytes: &[u8]) {
        self.steps
            .push(format!("{:?}", String::from_utf8_lossy(bytes)));
        if bytes.len() > PIECE {
            let most = [PIECE, PIECE, ONE_FEED][self.splits.roll(3)];
            for piece in bytes.chunks(most) {
                self.feed(piece);
            }
            return;
        }
        let (first, second) = bytes.split_at(self.splits.roll(bytes.len() + 1));
        self.feed(first);
        self.feed(second);
    }

    fn feed(&mut self, piece: &[u8]) {
        let answered = self.often.feed(piece);
        assert_eq!(self.seldom.feed(piece), answered, "{}", self.said());
        self.is_done();
    }

    fn said(&self) -> String {
        // The last things done are what tells: a flood before them is
        // too long to read.
        let from = self.steps.len().saturating_sub(12);
        let last: Vec<String> = self.steps[from..]
            .iter()
            .map(|step| step.chars().take(200).collect())
            .collect();
        format!("{} ... {}", self.steps[0], last.join(" "))
    }

    fn is_done(&mut self) {
        let _made = self.often.blocks().count();
        let often = self.often.latest();
        let seldom = self.seldom.latest();
        assert_eq!(seldom, often, "{}", self.said());
        assert_eq!(
            self.seldom.selected_text(),
            self.often.selected_text(),
            "{}",
            self.said()
        );
        assert_eq!(self.seldom.prompt(), self.often.prompt(), "{}", self.said());
        assert_eq!(self.seldom.size(), self.often.size(), "{}", self.said());
        self.have_the_same_to_copy();
        if self.looks.roll(READ_ONE_IN) == 0 {
            self.are_read();
        }
    }

    // What is read of a block with no line made: of the last that
    // ended, and of the newest there were at the last read.
    fn have_the_same_to_copy(&self) {
        let ended = self.often.last_ended_block();
        assert_eq!(self.seldom.last_ended_block(), ended, "{}", self.said());
        let newest = self.known.iter().rev().take(3);
        for block in newest.chain(&ended) {
            assert_eq!(
                self.seldom.block_offers(*block),
                self.often.block_offers(*block),
                "{}",
                self.said()
            );
            for part in [BlockPart::Command, BlockPart::Output, BlockPart::Both] {
                assert!(
                    self.seldom.block_text(*block, part) == self.often.block_text(*block, part),
                    "{part:?} of {block:?}: {}",
                    self.said()
                );
            }
        }
    }

    fn are_read(&mut self) {
        let once = read(&mut self.seldom);
        let again = read(&mut self.seldom);
        assert!(once == again, "read twice: {}", self.said());
        let often = read(&mut self.often);
        assert!(once == often, "read: {}", self.said());
        self.known = often.iter().map(|(block, ..)| *block).collect();
        self.steps.push("(read)".to_owned());
        // No frame, as nothing changed: a read is no change.
        assert_eq!(self.seldom.latest(), self.often.latest(), "{}", self.said());
    }

    fn resize(&mut self, size: GridSize, dice: &mut Dice) {
        let heights = with_a_box(quarters(dice, 4), quarters(dice, 7), quarters(dice, 9));
        self.size = size;
        self.often.resize_in_pane(size, heights);
        self.seldom.resize_in_pane(size, heights);
        self.steps.push(format!("{size:?} in {heights:?}"));
        self.is_done();
    }

    fn scroll(&mut self, dice: &mut Dice) {
        let quarters = u16::try_from(dice.roll(160)).expect("under 160");
        let rows = RowsUp::new(f32::from(quarters) / 4.0 - 12.0);
        self.often.scroll(rows);
        self.seldom.scroll(rows);
        self.steps.push(format!("(scrolled {rows:?})"));
        self.is_done();
    }

    fn rest(&mut self) {
        self.often.rest();
        self.seldom.rest();
        self.steps.push("(at rest)".to_owned());
        self.is_done();
    }

    fn select(&mut self, dice: &mut Dice) {
        let by = [By::Character, By::Word, By::Line][dice.roll(3)];
        let whats = [
            Selecting::Begins {
                at: spot(dice, self.size),
                by,
            },
            Selecting::GoesTo(spot(dice, self.size)),
            Selecting::Ends,
        ];
        for what in whats.into_iter().take(1 + dice.roll(3)) {
            self.steps.push(format!("({what:?})"));
            self.often.select(what);
            self.seldom.select(what);
            self.is_done();
        }
    }

    // A block is picked: the one above, the one below, or none.
    fn pick(&mut self, dice: &mut Dice) {
        let what = [
            Picking::Beside(Beside::Above),
            Picking::Beside(Beside::Below),
            Picking::Nothing,
        ][dice.roll(3)];
        self.often.pick(what);
        self.seldom.pick(what);
        self.steps.push(format!("({what:?})"));
        self.is_done();
    }

    // A command ends, a prompt is drawn and typed at, and the next
    // starts: now and then with no end, or no prompt.
    fn next_command(&mut self, dice: &mut Dice) {
        let mut sent = String::from(".\r\n");
        if dice.roll(5) > 0 {
            sent.push_str(&ours(&format!("D;{}", dice.roll(3)), "ms=5;"));
        }
        if dice.roll(5) > 0 {
            sent.push_str(&[&ours("A", ""), "\x1b[m> ", &ours("B", ""), "typed"].concat());
        }
        self.write(sent.as_bytes());
        if dice.roll(3) == 0 {
            // Its command not started yet: what is written is under a prompt.
            return;
        }
        self.write(["\r\n", &ours("C", "line=typed;")].concat().as_bytes());
    }

    // One mark alone and out of its turn, after rows that have just
    // left the screen: a shell is not held to the order of its marks.
    fn stray_mark(&mut self, dice: &mut Dice) {
        let (kind, more) =
            [("A", ""), ("B", ""), ("C", "line=typed;"), ("D;1", "ms=5;")][dice.roll(4)];
        let before = rows_of(dice, usize::from(self.size.rows) * 3);
        self.write([&before, &ours(kind, more), "after"].concat().as_bytes());
    }

    // What takes the rows above the screen, after rows that have just
    // left it, in one write: those are still above it at that byte.
    fn takes_the_rows_above(&mut self, taker: &str, dice: &mut Dice) {
        let before = rows_of(dice, usize::from(self.size.rows) * 3);
        self.write([&before, taker].concat().as_bytes());
    }

    fn on_the_alternate_screen(&mut self, dice: &mut Dice) {
        self.takes_the_rows_above(TO_ALTERNATE, dice);
        self.write(b"\x1b[Hdrawn\r\nthere");
        match dice.roll(4) {
            0 => self.resize(any_size(dice), dice),
            1 => self.write(RESET.as_bytes()),
            2 => self.next_command(dice),
            _ => {}
        }
        self.write(TO_MAIN.as_bytes());
    }

    fn step(&mut self, dice: &mut Dice, flood: bool) {
        match dice.roll(20) {
            0..=1 => self.resize(any_size(dice), dice),
            3 if dice.roll(2) == 0 => self.pick(dice),
            2..=3 => self.scroll(dice),
            4 => self.rest(),
            5..=6 => self.select(dice),
            7..=9 => self.next_command(dice),
            10 => self.takes_the_rows_above(ERASE_ABOVE, dice),
            11 => self.takes_the_rows_above(RESET, dice),
            12 => self.on_the_alternate_screen(dice),
            13 => self.write(CLEAR.as_bytes()),
            16 => self.stray_mark(dice),
            14..=15 if flood => {
                let rows = flooded(dice, self.size);
                self.write(rows.as_bytes());
            }
            _ => self.write(written(dice).as_bytes()),
        }
    }
}

// So many quarters of a row at most, in rows.
fn quarters(dice: &mut Dice, most: u8) -> f32 {
    f32::from(u8::try_from(dice.roll(most.into())).expect("under its most")) / 4.0
}

// Anywhere a pane of this size shows, and a row and a column past it.
fn spot(dice: &mut Dice, size: GridSize) -> Spot {
    Spot {
        down: RowsDown::of_rows(dice.roll(usize::from(size.rows) + 1)),
        column: u16::try_from(dice.roll(usize::from(size.columns) + 1)).expect("a column"),
    }
}

fn lines<L: IntoIterator<Item = String>>(of: L) -> String {
    of.into_iter()
        .flat_map(|line| [line, "\r\n".to_owned()])
        .collect()
}

// So many lines at most, each of a row or of a few.
fn rows_of(dice: &mut Dice, most: usize) -> String {
    lines((0..dice.roll(most + 1)).map(|number| match dice.roll(4) {
        0 => "w".repeat(dice.roll(90)),
        _ => number.to_string(),
    }))
}

// More rows than a screen holds above it: short lines, lines of many
// rows, those and then these, these and then those, or one line with
// no end.
fn flooded(dice: &mut Dice, size: GridSize) -> String {
    let width = usize::from(size.columns).min(LONGEST_ROW);
    let short = |count: usize| lines((0..count).map(|line| line.to_string()));
    let long = |rows: usize| lines((0..rows / 3).map(|_| "l".repeat(width * 3)));
    let rows = MOST_ROWS / 2 + dice.roll(MOST_ROWS / 2);
    match dice.roll(5) {
        0 => short(rows),
        1 => long(rows),
        2 => [short(rows / 2), long(rows / 2)].concat(),
        3 => [long(rows / 2), short(rows / 2)].concat(),
        _ => "e".repeat(width * rows),
    }
}

fn run(seed: u64, flood: bool) {
    let mut dice = Dice::new(seed);
    let mut two = Two::new(seed, &mut dice, flood);
    for _ in 0..=dice.roll(if flood { 8 } else { 24 }) {
        two.step(&mut dice, flood);
    }
    two.write(END_OF_LINE);
    two.are_read();
}

// Nothing of Flux's own is logged as a warning or worse: a row lost
// above the screen is.
fn every_seed(seeds: u64, flood: bool) {
    let ((), lines) = logged_by(|| (0..seeds).for_each(|seed| run(seed, flood)));
    let said: Vec<_> = lines
        .iter()
        .filter(|line| line.target.starts_with("flux") && line.level <= log::Level::Warn)
        .map(|line| (line.level, &line.text))
        .collect();
    assert!(said.is_empty(), "{said:?}");
}

// The two terminals above would be alike with no line in their blocks
// at all. So one is held to what was written: whenever its blocks are
// read, every line that has left its screen is in them, and no other.
#[test]
fn every_line_that_has_left_the_screen_is_in_the_blocks_whenever_they_are_read() {
    const READ_AFTER: [usize; 6] = [1, 2, 40, 1_999, 2_000, MOST_ROWS];
    let numbers = |terminal: &mut Terminal| -> Vec<usize> {
        let blocks = terminal.blocks();
        let lines = blocks.flat_map(|block| block.lines().map(Line::text).collect::<Vec<_>>());
        lines.filter_map(|text| text.parse().ok()).collect()
    };
    for marked in [false, true] {
        let (mut terminal, starts) = if marked {
            let start = [&ours("A", ""), "> ", &ours("B", ""), "\r\n", &ours("C", "")].concat();
            (
                Terminal::new(size(8, 3), setup().with_nonce(nonce())),
                start,
            )
        } else {
            (Terminal::new(size(8, 3), setup()), String::new())
        };
        assert_eq!(terminal.feed(starts.as_bytes()), b"");
        for line in 0..MOST_ROWS {
            assert_eq!(terminal.feed(format!("{line}\r\n").as_bytes()), b"");
            let written = line + 1;
            if READ_AFTER.contains(&written) {
                // The last two are on the screen still, over the cursor's row.
                let left: Vec<usize> = (0..written.saturating_sub(2)).collect();
                assert_eq!(
                    numbers(&mut terminal),
                    left,
                    "marks {marked}, {written} written"
                );
            }
        }
    }
}

#[test]
fn a_terminal_read_after_everything_and_one_read_seldom_are_alike_at_every_take() {
    every_seed(SEEDS, false);
}

#[test]
fn so_they_are_where_more_rows_are_written_than_a_screen_holds_above_it() {
    every_seed(FLOODS, true);
}
