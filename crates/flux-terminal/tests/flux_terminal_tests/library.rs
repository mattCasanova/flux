use flux_cells::{Ansi, Cell, CellKind, Row};
use flux_screenbuffer::ScreenBuffer;
use flux_terminal::Terminal;

use crate::helpers::{CUT, WIDE, rows, shown, size, terminal, write};

// Where the lines Flux keeps are not, row for row, what the
// terminal's library would have kept: the cases the generated test
// leaves out (`generated.rs`), each held here to what it is.

const BLUE: &[u8] = b"\x1b[44m";

fn on_blue(character: char) -> Cell {
    Cell::new(character).with_background(Ansi::Blue.color())
}

const EDGE: Cell = Cell::BLANK.of_kind(CellKind::EdgeSpacer);

// A wide character written where one column is left goes to the
// next row, and the library leaves a spacer in the column, in the
// look of the moment. A line kept has no spacer, and one wrapped
// again gets a plain one, as the library's own wrap gives it: so a
// colored bar that wrapped at a wide character has one cell of no
// color at its row's edge once it has left the screen.
#[test]
fn the_spacer_at_the_edge_of_a_colored_row_is_in_no_color_once_its_row_is_lifted() {
    let written = [BLUE, "abcd\u{6f22}e".as_bytes(), b"\x1b[m\r\nx\r\ny\r\nz"].concat();
    let mut wide_in_blue = vec![
        on_blue(WIDE).of_kind(CellKind::Wide),
        on_blue(' ').of_kind(CellKind::WideSpacer),
    ];
    wide_in_blue.push(on_blue('e'));
    let bar = |edge: Cell| {
        let mut cells: Vec<Cell> = "abcd".chars().map(on_blue).collect();
        cells.push(edge);
        Row::new(cells).wrapping()
    };

    let mut on_screen = ScreenBuffer::new(size(5, 6));
    write(&mut on_screen, &written);
    assert_eq!(
        on_screen.rows()[..2],
        [
            bar(on_blue(' ').of_kind(CellKind::EdgeSpacer)),
            Row::new(wide_in_blue.clone())
        ],
        "written, the spacer is blue"
    );

    let mut lifted = terminal(size(5, 2));
    assert_eq!(lifted.feed(&written), b"");
    lifted.resize(size(5, 6));
    let (drawn, _) = shown(&mut lifted);
    assert_eq!(drawn[..2], [bar(EDGE), Row::new(wide_in_blue.clone())]);

    let mut wrapped_by_the_library = ScreenBuffer::new(size(6, 6));
    write(&mut wrapped_by_the_library, &written);
    assert_eq!(wrapped_by_the_library.resize(size(5, 6)), []);
    assert_eq!(
        wrapped_by_the_library.rows()[..2],
        [bar(EDGE), Row::new(wide_in_blue)],
        "and the library's own wrap leaves it in no color too"
    );
}

// The library fills a row that comes in at the screen's foot with
// the background of the moment, and a row the cursor only moves
// down onto it leaves as it is. A screen made taller takes its
// kept rows back in the library and stays full, so its next line
// comes in at the foot. Flux has lifted those rows: its taller
// screen has empty rows at its foot, the next line is written on
// one, and no row comes in.
#[test]
fn a_line_written_after_a_taller_size_is_not_filled_with_its_background() {
    const AFTER: &[u8] = b"\x1b[44m\r\n4\r\n5\x1b[m";
    let five = Row::new(vec![on_blue('5')]);
    let filled = Row::new("5     ".chars().map(on_blue).collect());

    let mut kept_by_the_library = ScreenBuffer::new(size(6, 2));
    write(&mut kept_by_the_library, b"1\r\n2\r\n3");
    assert_eq!(kept_by_the_library.resize(size(6, 4)), []);
    write(&mut kept_by_the_library, AFTER);
    assert_eq!(kept_by_the_library.rows()[3], filled);

    let mut lifted = terminal(size(6, 2));
    assert_eq!(lifted.feed(b"1\r\n2\r\n3"), b"");
    lifted.resize(size(6, 4));
    assert_eq!(lifted.feed(AFTER), b"");
    let (drawn, cursor) = shown(&mut lifted);
    assert_eq!(
        drawn,
        [
            Row::from("2"),
            Row::from("3"),
            Row::new(vec![on_blue('4')]),
            five
        ]
    );
    assert_eq!(cursor, (1, 3));
}

// The library's cursor never goes above the screen's first row. So
// where a wider screen joins the cursor's row to the row before it,
// and the cursor's row is the screen's first, the joined row is
// left above the screen, padded with blanks to the screen's edge
// and said to go on; the cursor's row is blank, with the cursor at
// its start. A screen of one row is where it comes up: a line
// half typed that wrapped, in a pane then made wider.
//
// What is typed next is written on the blank row. Once both rows
// have left the screen, the first is kept with the blanks it was
// padded with, and what was typed after it is a line of its own.
// Nothing written is lost.
#[test]
fn a_cursors_row_joined_above_the_screens_first_row_leaves_the_screen_blank() {
    let mut lifted = terminal(size(5, 1));
    assert_eq!(lifted.feed(b"abcdefg"), b"");
    assert_eq!(shown(&mut lifted), (rows(["fg"]), (2, 0)));
    lifted.resize(size(10, 1));
    assert_eq!(
        shown(&mut lifted),
        (rows([""]), (0, 0)),
        "the line is above the screen, whole"
    );
    lifted.resize(size(10, 3));
    assert_eq!(
        shown(&mut lifted),
        (
            vec![
                Row::from("abcdefg   ").wrapping(),
                Row::default(),
                Row::default()
            ],
            (0, 1)
        ),
        "a taller screen shows it again, with the cursor under it"
    );
    lifted.resize(size(10, 1));
    assert_eq!(lifted.feed(b" rx\r\nnext\r\n"), b"");
    lifted.resize(size(10, 6));
    assert_eq!(
        shown(&mut lifted),
        (rows(["abcdefg   ", " rx", "next", "", "", ""]), (0, 3))
    );
    lifted.resize(size(30, 6));
    assert_eq!(
        shown(&mut lifted),
        (rows(["abcdefg   ", " rx", "next", "", "", ""]), (0, 3))
    );
}

// A line that fills its row and then has a blank written after it:
// the blank is on a row of its own, which the screen gives as a row
// of nothing, as it trims every row's blanks. Joined, the line is
// its first row and no more, and wrapped again at that width it is
// one row where the screen had two. The blank a program wrote last
// on a line is not kept, on such a line as on any other.
#[test]
fn a_line_that_ended_on_a_blank_past_its_rows_edge_is_a_row_shorter_once_lifted() {
    const WRITTEN: &[u8] = b"abcde \r\nx\r\ny\r\nz";

    let mut on_screen = ScreenBuffer::new(size(5, 8));
    write(&mut on_screen, WRITTEN);
    assert_eq!(
        on_screen.rows()[..3],
        [
            Row::from("abcde").wrapping(),
            Row::default(),
            Row::from("x")
        ]
    );

    let mut lifted = terminal(size(5, 2));
    assert_eq!(lifted.feed(WRITTEN), b"");
    lifted.resize(size(5, 8));
    assert_eq!(
        shown(&mut lifted),
        (rows(["abcde", "x", "y", "z", "", "", "", ""]), (1, 3))
    );
}

// A wide character whose second cell was erased, and with nothing
// after it on its line. Where a wider screen brings it up to the row
// before and one column is left there, the library leaves a spacer
// in that column and the character on a row of its own, though it
// has one cell. Where a narrower screen ends at that column the
// library leaves it there. Flux has one rule for both widths: the
// last of its row, it asks for the one cell it has.
#[test]
fn a_cut_character_that_ends_its_line_is_left_on_a_row_of_its_own_by_a_wider_library_alone() {
    let written = "abcdef\u{6f22}\x1b[D\x1b[X\r\nx\r\ny\r\nz".as_bytes();
    let mut whole: Vec<Cell> = "abcdef".chars().map(Cell::new).collect();
    whole.push(CUT);
    let whole = Row::new(whole);
    let mut short: Vec<Cell> = "abcdef".chars().map(Cell::new).collect();
    short.push(EDGE);

    let mut wider = ScreenBuffer::new(size(5, 6));
    write(&mut wider, written);
    assert_eq!(wider.resize(size(7, 6)), []);
    assert_eq!(
        wider.rows()[..2],
        [Row::new(short).wrapping(), Row::new(vec![CUT])]
    );
    let mut narrower = ScreenBuffer::new(size(9, 6));
    write(&mut narrower, written);
    assert_eq!(narrower.resize(size(7, 6)), []);
    assert_eq!(narrower.rows()[..2], [whole.clone(), Row::from("x")]);

    for columns in [5, 9] {
        let mut lifted = terminal(size(columns, 2));
        assert_eq!(lifted.feed(written), b"");
        lifted.resize(size(7, 6));
        let (drawn, _) = shown(&mut lifted);
        assert_eq!(drawn[..2], [whole.clone(), Row::from("x")], "{columns}");
    }
}

// Ten columns of it are a row, so this is 1,006 rows: on a screen
// of four rows, 1,002 above it, of which the first thousand are
// given up while the line is still being written.
const LONG_LINE: usize = 10_060;
const KEPT_OF_IT: usize = 10_000;

fn long_line() -> String {
    "0123456789".chars().cycle().take(LONG_LINE).collect()
}

fn widths(drawn: &[Row]) -> Vec<usize> {
    drawn.iter().map(|row| row.cells().len()).collect()
}

fn text(drawn: &[Row]) -> String {
    drawn
        .iter()
        .flat_map(|row| row.cells().iter().map(|cell| cell.character()))
        .collect()
}

// The last characters of the long line.
fn tail(line: &str, characters: usize) -> String {
    line.chars().skip(LONG_LINE - characters).collect()
}

// The long line written on a screen of ten columns by four rows,
// which is then seven columns by forty: the part of it kept is
// 1,428 rows of seven and one of four, and its rest, sixty
// characters, is on the screen as eight rows of seven and one of
// four.
fn with_the_long_line_at_a_new_width(line: &str) -> Terminal {
    let mut lifted = terminal(size(10, 4));
    assert_eq!(lifted.feed(line.as_bytes()), b"");
    lifted.resize(size(7, 40));
    lifted
}

// A line with a thousand rows or more above the screen is kept in
// part while it is still being written, and its rest is still the
// screen's. Each part is then wrapped by its own keeper. At a new
// width the part kept ends on a short row, as its rest is not its
// own to fill the row with, and the library wraps the rest from its
// own first column: so the pane shows one short row in the middle
// of the line, where a screen that kept its own rows wraps the line
// whole.
#[test]
fn a_line_kept_in_part_has_a_short_row_at_its_seam_at_a_new_width() {
    let line = long_line();

    let mut on_screen = ScreenBuffer::new(size(10, 4));
    write(&mut on_screen, line.as_bytes());
    assert_eq!(on_screen.resize(size(7, 40)), []);
    assert_eq!(
        widths(&on_screen.rows()),
        [vec![7; 39], vec![1]].concat(),
        "a screen that kept its own rows wraps the line whole"
    );

    let mut lifted = with_the_long_line_at_a_new_width(&line);
    let (drawn, cursor) = shown(&mut lifted);
    assert_eq!(KEPT_OF_IT % 7, 4);
    assert_eq!(
        widths(&drawn),
        [vec![7; 30], vec![4], vec![7; 8], vec![4]].concat(),
        "the short row of the part kept is the 31st"
    );
    assert!(drawn[..39].iter().all(Row::wraps), "it is one line still");
    assert!(!drawn[39].wraps());
    assert_eq!(
        text(&drawn),
        tail(&line, 274),
        "no character is lost or drawn twice at the seam"
    );
    assert_eq!(cursor, (4, 39));
}

// The seam lasts until the line's rest has left the screen: joined
// onto the part kept, the line is one again, and is wrapped whole.
#[test]
fn the_seam_is_gone_once_the_lines_rest_has_left_the_screen() {
    let line = long_line();
    let mut lifted = with_the_long_line_at_a_new_width(&line);
    let pushed_off = ["\r\n", &"x\r\n".repeat(45)].concat();
    assert_eq!(lifted.feed(pushed_off.as_bytes()), b"");
    lifted.resize(size(7, 60));
    let (drawn, _) = shown(&mut lifted);
    // Twenty rows of room: the six rows of `x` that left the
    // screen, and above them the line's last fourteen.
    assert_eq!(LONG_LINE % 7, 1);
    assert_eq!(
        widths(&drawn[..20]),
        [vec![7; 13], vec![1], vec![1; 6]].concat()
    );
    assert!(drawn[..13].iter().all(Row::wraps));
    assert!(!drawn[13].wraps());
    assert_eq!(text(&drawn[..14]), tail(&line, 92));
}
