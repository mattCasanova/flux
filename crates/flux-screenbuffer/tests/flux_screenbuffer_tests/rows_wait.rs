use flux_cells::Row;
use flux_math::GridSize;
use flux_screenbuffer::{Happened, ScreenBuffer};

use crate::helpers::{as_rows, osc, rows_go, text};
use crate::lifting::{
    Dice, Lines, assert_same_rows, fed_and_not_lifted, lifted_at_every_byte, lifted_when_told,
    one_more_wait, said, split,
};

const WIDE: char = '\u{6f22}';

const SMALL: GridSize = GridSize {
    columns: 5,
    rows: 3,
};
const USUAL: GridSize = GridSize {
    columns: 80,
    rows: 24,
};
const LARGE: GridSize = GridSize {
    columns: 400,
    rows: 100,
};

// A scroll of more rows than any screen here has: every row of the
// screen goes off its top.
const END: &[u8] = b"\x1b[9999S";

// The most a sequence's number can say: the parser holds a larger
// one to this.
const MOST_REPEATS: usize = 65_535;

// One thing a made-up program writes. Each line it writes begins
// with its own number, so a line lost, or given twice, or out of
// its turn, is told from the lines that come out.
#[derive(Clone, Copy)]
enum Writes {
    // A numbered line, on a row of its own.
    Line,
    // One with up to this many more characters, so it may wrap.
    Long(usize),
    // One with up to this many more, some of them wide.
    Wide(usize),
    // Up to this many more characters on the line last written.
    More(usize),
    // The last character again, up to this many times (`CSI n b`).
    Repeat(usize),
    // Rows scrolled off the top (`CSI n S`), up to two screens.
    Scroll,
    // Lines deleted at the first row (`CSI n M`), up to two screens.
    Delete,
    // A numbered line, and then the whole screen erased (`CSI 2 J`).
    // The line is there so the screen has something on it: the
    // library's erase of an empty one moves a blank row or none by
    // whether a row waits above it, which turns on when a lift was.
    Erase,
    // An OSC, numbered.
    Mark,
}

struct Written {
    bytes: Vec<u8>,
    lines: Vec<String>,
    marks: usize,
    // The cursor is just after the last character of the last line.
    at_line_end: bool,
}

impl Written {
    // `steps` things, each one of `kinds` by the dice, and at the
    // end a scroll of the whole screen, so every line is above it.
    // Text is only ever written on the last row, which a line feed
    // has just made blank.
    fn by(dice: &mut Dice, size: GridSize, steps: usize, kinds: &[Writes]) -> Self {
        let mut written = Self::new();
        for _ in 0..steps {
            let kind = kinds[dice.roll(kinds.len())];
            written.write(dice, size, kind);
        }
        written.end();
        written
    }

    const fn new() -> Self {
        Self {
            bytes: Vec::new(),
            lines: Vec::new(),
            marks: 0,
            at_line_end: false,
        }
    }

    fn end(&mut self) {
        self.bytes.extend(END);
    }

    fn write(&mut self, dice: &mut Dice, size: GridSize, kind: Writes) {
        let screen = usize::from(size.rows);
        match kind {
            Writes::Long(most) => self.line(&"x".repeat(dice.roll(most + 1))),
            Writes::Wide(most) => {
                let more: String = (0..dice.roll(most + 1))
                    .map(|_| if dice.roll(3) == 0 { WIDE } else { 'x' })
                    .collect();
                self.line(&more);
            }
            Writes::More(most) if self.at_line_end => {
                self.add(&"y".repeat(1 + dice.roll(most)));
            }
            Writes::Repeat(most) if self.at_line_end => {
                let times = 1 + dice.roll(most);
                self.bytes.extend(format!("\x1b[{times}b").bytes());
                let last = self.lines.last_mut().unwrap();
                let again = last.chars().last().unwrap();
                last.extend(std::iter::repeat_n(again, times));
            }
            Writes::Line | Writes::More(_) | Writes::Repeat(_) => self.line(""),
            Writes::Scroll => {
                self.moved(&format!("\x1b[{}S", 1 + dice.roll(2 * screen)));
            }
            Writes::Delete => {
                self.moved(&format!(
                    "\x1b[H\x1b[{}M\x1b[999;1H",
                    1 + dice.roll(2 * screen)
                ));
            }
            Writes::Erase => {
                self.line("");
                self.moved("\x1b[2J");
            }
            Writes::Mark => {
                self.bytes
                    .extend(format!("\x1b]133;A;{}\x07", self.marks).bytes());
                self.marks += 1;
            }
        }
    }

    fn line(&mut self, more: &str) {
        self.bytes.extend(b"\r\n");
        self.lines.push(String::new());
        self.add(&format!("{}:{more}", self.lines.len()));
    }

    fn add(&mut self, text: &str) {
        self.bytes.extend(text.bytes());
        self.lines.last_mut().unwrap().push_str(text);
        self.at_line_end = true;
    }

    fn moved(&mut self, sequence: &str) {
        self.bytes.extend(sequence.bytes());
        self.at_line_end = false;
    }
}

// The same list, said by the first place two differ: a failure that
// printed both would print megabytes.
fn assert_same(given: &[String], written: &[String], what: &str) {
    let differ = given
        .iter()
        .zip(written)
        .position(|(given, written)| given != written);
    if let Some(at) = differ {
        let cut = |line: &String| line.chars().take(40).collect::<String>();
        panic!(
            "{what}: line {at} came out as {:?} ({} characters) and was written as {:?} ({})",
            cut(&given[at]),
            given[at].chars().count(),
            cut(&written[at]),
            written[at].chars().count()
        );
    }
    assert_eq!(given.len(), written.len(), "{what}: as many lines");
}

// Every line written comes out once, in order, to a caller that
// lifts each time it is told rows wait and at no other time: fed
// whole, in parts of a few bytes, and in parts of thousands. Each
// is held to the rows lifted a byte at a time, row for row, so a
// blank row lost is missed no more than a written one.
fn nothing_is_lost(size: GridSize, written: &Written, seed: u64) {
    let held_to = lifted_at_every_byte(&mut ScreenBuffer::new(size), &written.bytes);
    assert_same(&Lines::of(&held_to), &written.lines, "a byte at a time");
    same_rows_however_fed(size, &written.bytes, &held_to, seed);
}

fn same_rows_however_fed(size: GridSize, bytes: &[u8], held_to: &[Row], seed: u64) {
    let whole: &[&[u8]] = &[bytes];
    let mut dice = Dice::new(seed);
    let small = split(bytes, &mut dice, 7);
    let large = split(bytes, &mut dice, 5_000);
    for (parts, what) in [(whole, "whole"), (&small, "small"), (&large, "large")] {
        let mut screen = ScreenBuffer::new(size);
        let (rows, waits) = lifted_when_told(&mut screen, parts);
        assert!(waits > 0, "{what}: rows waited at {size:?}");
        assert_same_rows(&rows, held_to, what);
        assert!(
            text(&screen).iter().all(String::is_empty),
            "{what}: nothing is left on the screen"
        );
    }
}

// Sixty-four kibibytes and more, which is one read of a shell's
// output, of lines of a few bytes each.
#[test]
fn no_line_is_lost_of_a_read_full_of_short_lines() {
    for size in [SMALL, USUAL, LARGE] {
        let written = Written::by(&mut Dice::new(1), size, 10_000, &[Writes::Line]);
        assert!(written.bytes.len() > 64 * 1024);
        nothing_is_lost(size, &written, 2);
    }
}

// A line feed is one byte and one row, which is the most rows a
// byte can be: with nothing between them, as many rows come out as
// left the screen. A read's worth of them, and a quarter of one at
// the largest size, where a row is four hundred cells to make.
#[test]
fn no_row_is_lost_of_a_read_of_nothing_but_line_feeds() {
    let read = vec![b'\n'; 64 * 1024];
    for (size, feeds) in [(SMALL, &*read), (USUAL, &read), (LARGE, &read[..16 * 1024])] {
        for parts in [
            vec![feeds],
            split(feeds, &mut Dice::new(3), 5_000),
            split(feeds, &mut Dice::new(4), 3),
        ] {
            let mut screen = ScreenBuffer::new(size);
            let (rows, waits) = lifted_when_told(&mut screen, &parts);
            assert!(waits > 0);
            assert_eq!(rows.len(), feeds.len() - usize::from(size.rows) + 1);
            assert!(rows.iter().all(|row| *row == Row::default()));
        }
    }
}

#[test]
fn no_line_is_lost_to_thousands_of_scrolls_with_text_between() {
    for (size, steps) in [(SMALL, 6_000), (USUAL, 1_500), (LARGE, 300)] {
        let kinds = [Writes::Line, Writes::Scroll, Writes::Scroll];
        let written = Written::by(&mut Dice::new(5), size, steps, &kinds);
        nothing_is_lost(size, &written, 6);
    }
}

// The rule's edge: a scroll, or a delete of lines, that would move
// one row more off the top than the library has room to keep. A
// few lines are written, and then rows are moved again and again
// with nothing between, as bytes between would be asked about
// first: the rows that wait go up by the same few each time. With
// one line more written first at each run, one of the runs comes to
// every count there is, the one that is a row short of room among
// them, and the row lost there would be the oldest, which is the
// screen's first row: so that row is written on, and not left blank
// by the line feed every other line here begins with.
#[test]
fn no_line_is_lost_at_the_one_row_a_scroll_or_a_delete_has_no_room_for() {
    let size = GridSize {
        columns: 10,
        rows: 7,
    };
    for moved in [4_usize, 7] {
        for lead in 7..=(7 + moved) {
            for (first, sequence) in [("", "S"), ("\x1b[H", "M")] {
                let mut written = Written::new();
                written.lines.push(String::new());
                written.add("first");
                for _ in 0..lead {
                    written.line("");
                }
                written.moved(first);
                for _ in 0..(2_100 / moved) {
                    written.moved(&format!("\x1b[{moved}{sequence}"));
                }
                written.end();
                let mut screen = ScreenBuffer::new(size);
                let (rows, waits) = lifted_when_told(&mut screen, &[&written.bytes]);
                assert!(waits > 0);
                let what = format!("{moved} rows moved by {sequence} after {lead} lines");
                assert_same(&Lines::of(&rows), &written.lines, &what);
                let held_to = lifted_at_every_byte(&mut ScreenBuffer::new(size), &written.bytes);
                assert_same_rows(&rows, &held_to, &what);
            }
        }
    }
}

#[test]
fn no_line_is_lost_to_lines_deleted_at_the_first_row_again_and_again() {
    for (size, steps) in [(SMALL, 6_000), (USUAL, 1_500), (LARGE, 300)] {
        let kinds = [Writes::Line, Writes::Delete, Writes::Delete];
        let written = Written::by(&mut Dice::new(7), size, steps, &kinds);
        nothing_is_lost(size, &written, 8);
    }
}

// A screen filled and erased, over and over: each erase moves a
// whole screen of rows off the top. At 23 and at 29 rows a whole
// number of screens is one row more than the library keeps.
#[test]
fn no_line_is_lost_to_a_full_screen_erased_again_and_again() {
    let sizes = [
        SMALL,
        USUAL,
        LARGE,
        GridSize {
            columns: 10,
            rows: 23,
        },
        GridSize {
            columns: 10,
            rows: 29,
        },
    ];
    for size in sizes {
        let mut written = Written::new();
        for _ in 0..(6_000 / usize::from(size.rows)) {
            for _ in 0..size.rows {
                written.line("");
            }
            written.moved("\x1b[2J");
        }
        written.end();
        nothing_is_lost(size, &written, 10);
    }
}

// A character again thousands of times is thousands of rows from a
// few bytes: more, on a narrow screen, than the library keeps, and
// all of one line.
#[test]
fn no_character_is_lost_to_one_repeated_more_times_than_there_are_rows_kept() {
    for (size, steps) in [(SMALL, 40), (USUAL, 60), (LARGE, 400)] {
        let kinds = [
            Writes::Line,
            Writes::Long(usize::from(size.columns)),
            Writes::Wide(usize::from(size.columns)),
            Writes::Repeat(MOST_REPEATS),
        ];
        let written = Written::by(&mut Dice::new(11), size, steps, &kinds);
        nothing_is_lost(size, &written, 12);
    }
}

fn mix(size: GridSize) -> Vec<Writes> {
    let (columns, rows) = (usize::from(size.columns), usize::from(size.rows));
    vec![
        Writes::Line,
        Writes::Line,
        Writes::Long(3 * columns),
        Writes::Wide(2 * columns),
        Writes::More(columns),
        Writes::Repeat(columns),
        Writes::Repeat((2 * columns * rows).min(MOST_REPEATS)),
        Writes::Scroll,
        Writes::Delete,
        Writes::Erase,
    ]
}

#[test]
fn no_line_is_lost_of_a_mix_of_all_of_them() {
    for (size, steps) in [(SMALL, 20_000), (USUAL, 5_000), (LARGE, 600)] {
        let written = Written::by(&mut Dice::new(13), size, steps, &mix(size));
        nothing_is_lost(size, &written, 14);
    }
}

// A few dozen bytes that are thousands of rows, cut in two at every
// byte, and fed a byte at a time.
#[test]
fn bytes_split_anywhere_lose_no_line() {
    let size = GridSize {
        columns: 4,
        rows: 3,
    };
    let bytes =
        b"\r\n1:x\x1b[9000b\r\n2:\x1b[2S\r\n3:abcdefghij\x1b[2J\r\n4:\x1b[4;1H\r\n5:\x1b[9999S";
    let lines = [
        format!("1:{}", "x".repeat(9_001)),
        "2:".to_owned(),
        "3:abcdefghij".to_owned(),
        "4:".to_owned(),
        "5:".to_owned(),
    ];
    for at in 0..=bytes.len() {
        let mut screen = ScreenBuffer::new(size);
        let (rows, waits) = lifted_when_told(&mut screen, &[&bytes[..at], &bytes[at..]]);
        assert!(waits > 0);
        assert_same(&Lines::of(&rows), &lines, &format!("split at {at}"));
    }
    let singly: Vec<&[u8]> = bytes.chunks(1).collect();
    let mut screen = ScreenBuffer::new(size);
    let (rows, _) = lifted_when_told(&mut screen, &singly);
    assert_same(&Lines::of(&rows), &lines, "a byte at a time");
}

// A screen taller than the rows the library keeps, full, and
// erased: the bound is out of the way for the erase, and rows are
// said to wait straight after it.
#[test]
fn no_line_is_lost_of_a_screen_taller_than_the_rows_kept_that_is_erased() {
    let size = GridSize {
        columns: 6,
        rows: 2_500,
    };
    let mut written = Written::new();
    for _ in 0..3_u8 {
        for _ in 0..size.rows {
            written.line("");
        }
        written.moved("\x1b[2J");
    }
    written.end();
    nothing_is_lost(size, &written, 16);
}

// Whatever a program might write, with no word here of what it
// comes to on the screen: text, some of it wide, tabs, line feeds
// and reverse ones, the cursor moved, scroll regions and origin
// mode set and reset, lines scrolled either way, inserted and
// deleted, characters inserted, deleted and repeated, erases, the
// column mode, the alternate screen and marks. The whole screen is
// erased only with a character just written, for the reason
// `Writes::Erase` gives. Nothing erases what waits above the screen
// (`CSI 3 J`, a reset): that would take from whoever lifts late
// what whoever lifts early already has.
fn anything(dice: &mut Dice, size: GridSize, steps: usize) -> Vec<u8> {
    let (columns, rows) = (usize::from(size.columns), usize::from(size.rows));
    let mut bytes = Vec::new();
    for _ in 0..steps {
        let some = 1 + dice.roll(2 * rows);
        let piece = match dice.roll(30) {
            0..=4 => (0..=dice.roll(columns + 3))
                .map(|_| ['a', 'b', ' ', WIDE][dice.roll(4)])
                .collect(),
            5..=8 => "\r\n".to_owned(),
            9 => "\n".to_owned(),
            10 => "\t".to_owned(),
            11 => "\x1bM".to_owned(),
            12 => ["\x1bD", "\x1bE"][dice.roll(2)].to_owned(),
            13 => format!("\x1b[{some}S"),
            14 => format!("\x1b[{some}T"),
            15 => format!("\x1b[{some}L"),
            16 => format!("\x1b[{some}M"),
            17 | 18 => format!("\x1b[{};{}H", 1 + dice.roll(rows), 1 + dice.roll(columns)),
            19 => {
                let top = 1 + dice.roll(rows);
                format!("\x1b[{top};{}r", top + dice.roll(rows))
            }
            20 => "\x1b[r".to_owned(),
            21 => ["\x1b[?6h", "\x1b[?6l"][dice.roll(2)].to_owned(),
            22 => "x\x1b[2J".to_owned(),
            23 => ["\x1b[J", "\x1b[1J", "\x1b[K"][dice.roll(3)].to_owned(),
            24 | 25 => format!("\x1b[{}b", 1 + dice.roll(2 * columns * rows)),
            26 => format!("\x1b[{some}@\x1b[{}P", 1 + dice.roll(columns)),
            27 => ["\x1b[?1049h", "\x1b[?1049l", "\x1b[?1049l"][dice.roll(3)].to_owned(),
            28 => ["\x1b[?3h", "\x1b[?3l"][dice.roll(2)].to_owned(),
            _ => "\x1b]133;A\x07".to_owned(),
        };
        bytes.extend(piece.bytes());
    }
    bytes.extend(b"\x1b[?1049l\x1b[r\x1b[?6l");
    bytes.extend(END);
    bytes
}

// The rule that stops a feed knows four sequences that move rows.
// Whatever else a program writes moves a row a byte at most, or the
// rule is wrong: so anything at all is fed, and what comes out is
// held, row for row, to what comes out a byte at a time.
#[test]
fn no_row_is_lost_of_anything_a_program_might_write() {
    for (size, steps, seed) in [(SMALL, 40_000, 21), (USUAL, 12_000, 23), (LARGE, 1_500, 25)] {
        let bytes = anything(&mut Dice::new(seed), size, steps);
        let held_to = lifted_at_every_byte(&mut ScreenBuffer::new(size), &bytes);
        assert!(held_to.iter().any(|row| !row.cells().is_empty()));
        same_rows_however_fed(size, &bytes, &held_to, seed + 1);
    }
}

// A row, or a thing told between rows.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Came {
    Row(String, bool),
    Thing(Happened),
}

// Everything that came to a caller that lifts at each thing told,
// in the order it came: the rows lifted at a thing before the
// thing. That rows waited is left out: it is told for no byte, and
// falls where the parts do.
fn in_order(size: GridSize, parts: &[&[u8]]) -> Vec<Came> {
    let mut screen = ScreenBuffer::new(size);
    let mut came = Vec::new();
    let row = |row: &Row| {
        let (text, wraps) = said(row);
        Came::Row(text, wraps)
    };
    for part in parts {
        let mut waits = 0;
        let mut feed = screen.feed(part);
        while let Some(happened) = feed.step() {
            came.extend(as_rows(feed.lift()).iter().map(row));
            if rows_go(&happened) {
                one_more_wait(&mut waits, part);
            } else {
                came.push(Came::Thing(happened));
            }
        }
    }
    came.extend(as_rows(screen.lift()).iter().map(row));
    came
}

#[test]
fn rows_lifted_at_a_thing_are_those_that_left_before_it_and_after_the_thing_before() {
    let size = GridSize {
        columns: 10,
        rows: 2,
    };
    let bytes = b"\x1b]0\x071\r\n2\r\n3\x1b]1\x07\x1b]2\x07\r\n4\r\n5\r\n6\x1b]3\x07\r\n7";
    let row = |text: &str| Came::Row(text.to_owned(), false);
    assert_eq!(
        in_order(size, &[bytes]),
        [
            Came::Thing(osc(b"0")),
            row("1"),
            Came::Thing(osc(b"1")),
            Came::Thing(osc(b"2")),
            row("2"),
            row("3"),
            row("4"),
            Came::Thing(osc(b"3")),
            row("5"),
        ]
    );
}

// Marks between lines, scrolls, erases and one line of thousands of
// rows that marks fall inside: the same rows come before the same
// marks however the bytes are split.
#[test]
fn bytes_split_anywhere_give_the_same_rows_before_the_same_things() {
    let size = GridSize {
        columns: 4,
        rows: 3,
    };
    let mut kinds = mix(size);
    kinds.extend([Writes::Mark, Writes::Mark, Writes::Repeat(3_000)]);
    let written = Written::by(&mut Dice::new(17), size, 2_000, &kinds);
    let whole = in_order(size, &[&written.bytes]);
    let marks = whole
        .iter()
        .filter(|came| matches!(came, Came::Thing(Happened::Osc { .. })))
        .count();
    assert_eq!(marks, written.marks);
    let mut dice = Dice::new(18);
    for longest in [1, 2, 7, 100, 3_000] {
        let parts = split(&written.bytes, &mut dice, longest);
        assert!(
            in_order(size, &parts) == whole,
            "in parts of up to {longest} bytes"
        );
    }
}

#[test]
fn a_few_bytes_cut_in_two_at_every_byte_give_the_same_rows_before_the_same_things() {
    let size = GridSize {
        columns: 4,
        rows: 3,
    };
    let bytes = b"\r\n1:x\x1b[5000b\x1b]1\x07\x1b[5000b\x1b]2\x07y\x1b[3000b\r\n2:\x1b]3\x07\x1b[2J\x1b]4\x07\r\n3:";
    let whole = in_order(size, &[bytes]);
    let rows = whole.iter().filter(|came| matches!(came, Came::Row(..)));
    assert_eq!(
        rows.count(),
        1 + 13_004 / 4 + 1 + 1,
        "a blank row, the first line's, the second line, and a blank one after the erase"
    );
    for at in 0..=bytes.len() {
        assert!(
            in_order(size, &[&bytes[..at], &bytes[at..]]) == whole,
            "split at {at}"
        );
    }
}

// Whoever does not lift is told that rows wait, once a feed, and
// has the screen it always had: its rows and its cursor are those
// of a screen that is lifted from, and the rows above it are still
// the library's to give back.
#[test]
fn a_caller_that_never_lifts_has_the_screen_and_the_rows_above_it_as_before() {
    let lines: Vec<String> = (1..=3_000_u16).map(|line| line.to_string()).collect();
    let bytes = lines.join("\r\n").into_bytes();
    let size = GridSize {
        columns: 10,
        rows: 3,
    };
    let taller = GridSize {
        columns: 10,
        rows: 53,
    };
    let mut never = ScreenBuffer::new(size);
    assert_eq!(fed_and_not_lifted(&mut never, &bytes), 1);
    let mut lifted = ScreenBuffer::new(size);
    let (rows, _) = lifted_when_told(&mut lifted, &[&bytes]);
    assert_eq!(Lines::of(&rows), lines[..2_997]);
    assert_eq!(text(&never), text(&lifted));
    assert_eq!(never.cursor(), lifted.cursor());
    drop(never.resize(taller));
    assert_eq!(text(&never), lines[2_947..]);
    drop(lifted.resize(taller));
    assert_eq!(text(&lifted)[..3], lines[2_997..]);
    assert!(text(&lifted)[3..].iter().all(String::is_empty));
}

#[test]
fn a_caller_that_never_lifts_has_the_same_screen_of_a_mix_as_one_that_lifts() {
    for size in [SMALL, USUAL] {
        let written = Written::by(&mut Dice::new(19), size, 3_000, &mix(size));
        let bytes = &written.bytes[..written.bytes.len() - END.len()];
        let mut never = ScreenBuffer::new(size);
        assert!(fed_and_not_lifted(&mut never, bytes) > 0);
        let mut lifted = ScreenBuffer::new(size);
        drop(lifted_when_told(&mut lifted, &[bytes]));
        assert_eq!(never.rows(), lifted.rows());
        assert_eq!(never.cursor(), lifted.cursor());
    }
}
