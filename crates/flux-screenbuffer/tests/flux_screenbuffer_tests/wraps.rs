use flux_cells::{Cell, CellKind, Row};
use flux_math::GridSize;
use flux_screenbuffer::ScreenBuffer;

use crate::helpers::{happened, screen};
use crate::lifting::all_said;

const WIDE: char = '\u{6f22}';

fn fed(columns: u16, rows: u16, bytes: &[u8]) -> ScreenBuffer {
    let mut screen = screen(columns, rows);
    feed(&mut screen, bytes);
    screen
}

fn feed(screen: &mut ScreenBuffer, bytes: &[u8]) {
    assert_eq!(happened(screen, bytes), []);
}

fn resized(screen: &mut ScreenBuffer, columns: u16, rows: u16) -> Vec<(String, bool)> {
    drop(screen.resize(GridSize { columns, rows }));
    all_said(&screen.rows())
}

fn row(text: &str, wraps: bool) -> (String, bool) {
    (text.to_owned(), wraps)
}

fn kinds(row: &Row) -> Vec<CellKind> {
    row.cells().iter().copied().map(Cell::kind).collect()
}

#[test]
fn a_row_whose_text_runs_on_into_the_next_says_so_and_the_last_row_of_it_does_not() {
    let screen = fed(5, 4, b"abcdefghijkl");
    assert_eq!(
        all_said(&screen.rows()),
        [
            row("abcde", true),
            row("fghij", true),
            row("kl", false),
            row("", false)
        ]
    );
}

#[test]
fn a_line_a_program_ended_does_not_wrap_however_full_its_row() {
    let screen = fed(5, 3, b"abcde\r\nfg\r\n");
    assert_eq!(
        all_said(&screen.rows()),
        [row("abcde", false), row("fg", false), row("", false)]
    );
}

// The library wraps only when the next character comes.
#[test]
fn text_that_just_fills_a_row_wraps_once_more_comes_and_not_before() {
    let mut screen = fed(5, 2, b"abcde");
    assert_eq!(
        all_said(&screen.rows()),
        [row("abcde", false), row("", false)]
    );
    feed(&mut screen, b"f");
    assert_eq!(
        all_said(&screen.rows()),
        [row("abcde", true), row("f", false)]
    );
}

// Seven characters, three of them spaces, on a screen five wide:
// the two spaces the first row ends in are in the middle of the
// line. A row that ends its line loses the blanks after its text,
// as before.
#[test]
fn a_row_that_wraps_keeps_the_blanks_at_its_end_and_one_that_does_not_is_trimmed() {
    let screen = fed(5, 3, b"abc   d\r\nef   ");
    assert_eq!(
        all_said(&screen.rows()),
        [row("abc  ", true), row(" d", false), row("ef", false)]
    );
}

#[test]
fn a_row_erased_after_it_wrapped_ends_its_line() {
    let screen = fed(5, 3, b"abcdefg\x1b[1;1H\x1b[K");
    assert_eq!(
        all_said(&screen.rows()),
        [row("", false), row("fg", false), row("", false)]
    );
}

#[test]
fn a_narrower_and_then_a_wider_screen_say_truly_which_rows_wrap() {
    let mut screen = fed(10, 6, b"abcdefghijklm\r\nno\r\n$ ");
    assert_eq!(
        all_said(&screen.rows())[..3],
        [row("abcdefghij", true), row("klm", false), row("no", false)]
    );
    assert_eq!(
        resized(&mut screen, 4, 6),
        [
            row("ijkl", true),
            row("m", false),
            row("no", false),
            row("$", false),
            row("", false),
            row("", false)
        ],
        "the cursor's row stays where it was, and two rows are above the screen"
    );
    assert_eq!(
        resized(&mut screen, 20, 6)[..3],
        [
            row("abcdefghijklm", false),
            row("no", false),
            row("$", false)
        ]
    );
}

#[test]
fn a_wide_character_is_a_wide_cell_and_the_spacer_after_it() {
    let screen = fed(10, 2, format!("a{WIDE}b").as_bytes());
    assert_eq!(
        kinds(&screen.rows()[0]),
        [
            CellKind::Ordinary,
            CellKind::Wide,
            CellKind::WideSpacer,
            CellKind::Ordinary
        ]
    );
    assert_eq!(
        screen.rows()[0].cells()[2],
        Cell::BLANK.of_kind(CellKind::WideSpacer)
    );
}

// The cell left at the row's end is the wrap's, and the character
// starts the next row with its own spacer after it.
#[test]
fn a_wide_character_that_did_not_fit_leaves_a_spacer_at_the_edge_of_a_row_that_wraps() {
    let screen = fed(4, 2, format!("abc{WIDE}d").as_bytes());
    let rows = screen.rows();
    assert!(rows[0].wraps());
    assert_eq!(
        kinds(&rows[0]),
        [
            CellKind::Ordinary,
            CellKind::Ordinary,
            CellKind::Ordinary,
            CellKind::EdgeSpacer
        ]
    );
    assert_eq!(
        kinds(&rows[1]),
        [CellKind::Wide, CellKind::WideSpacer, CellKind::Ordinary]
    );
    assert!(!rows[1].wraps());
}

// The library puts the spacer at the edge in as it wraps a line
// again, and takes it out where the character fits once more. The
// blank after a wide character that ends its line stays with it.
#[test]
fn a_new_width_puts_the_spacer_at_the_edge_in_and_takes_it_out_again() {
    let mut screen = fed(4, 4, format!("\r\n\r\n{WIDE}{WIDE}\r\n$ ").as_bytes());
    let pair = [CellKind::Wide, CellKind::WideSpacer];
    assert_eq!(kinds(&screen.rows()[2]), [pair, pair].concat());
    drop(screen.resize(GridSize {
        columns: 3,
        rows: 4,
    }));
    let narrower = screen.rows();
    assert_eq!(
        kinds(&narrower[1]),
        [CellKind::Wide, CellKind::WideSpacer, CellKind::EdgeSpacer]
    );
    assert!(narrower[1].wraps());
    assert_eq!(kinds(&narrower[2]), pair);
    assert!(!narrower[2].wraps());
    drop(screen.resize(GridSize {
        columns: 4,
        rows: 4,
    }));
    assert_eq!(kinds(&screen.rows()[2]), [pair, pair].concat());
    assert!(!screen.rows()[2].wraps());
}

// A row's cells do not turn on a color: the blank after a wide
// character that ends its line is there on the default background
// as it is on a colored one.
#[test]
fn a_row_that_ends_in_a_wide_character_has_both_its_cells_in_any_color() {
    for sequence in ["", "\x1b[44m"] {
        let screen = fed(10, 2, format!("{sequence}a{WIDE}").as_bytes());
        assert_eq!(
            kinds(&screen.rows()[0]),
            [CellKind::Ordinary, CellKind::Wide, CellKind::WideSpacer],
            "{sequence:?}"
        );
    }
}

#[test]
fn every_other_cell_is_an_ordinary_one() {
    let screen = fed(10, 2, b"a\tb \x1b[41m \x1b[m");
    assert!(
        kinds(&screen.rows()[0])
            .iter()
            .all(|kind| *kind == CellKind::Ordinary)
    );
}
