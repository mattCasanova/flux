use flux_cells::Row;
use flux_math::GridSize;
use flux_screenbuffer::ScreenBuffer;

use crate::helpers::{as_rows, happened, screen};
use crate::lifting::{fed_and_not_lifted, lifted_when_told};

// The rows the screen keeps above it at most, the library's bound.
const KEPT: usize = 2_000;

fn fed(columns: u16, rows: u16, bytes: &[u8]) -> ScreenBuffer {
    let mut screen = screen(columns, rows);
    drop(happened(&mut screen, bytes));
    screen
}

fn numbered(lines: usize) -> Vec<u8> {
    (0..lines)
        .flat_map(|number| format!("{number}\r\n").into_bytes())
        .collect()
}

#[test]
fn the_rows_that_wait_above_the_screen_are_read_oldest_first_and_none_is_taken() {
    let mut screen = fed(10, 3, b"1\r\n2\r\n3\r\n4\r\n5");
    assert_eq!(screen.above(10), [Row::from("1"), Row::from("2")]);
    assert_eq!(screen.above(usize::MAX), [Row::from("1"), Row::from("2")]);
    assert_eq!(
        screen.above(1),
        [Row::from("2")],
        "the newest, where not all"
    );
    assert_eq!(screen.above(0), []);
    assert_eq!(
        as_rows(screen.lift()),
        [Row::from("1"), Row::from("2")],
        "a read took nothing"
    );
    assert_eq!(screen.above(10), []);
}

#[test]
fn a_screen_with_nothing_above_it_gives_none() {
    assert_eq!(fed(10, 3, b"1\r\n2").above(10), []);
}

// A lift takes whole lines, so what is above the screen after one
// is the start of the line its first row goes on from.
#[test]
fn after_a_lift_the_rows_that_wait_are_the_start_of_the_line_the_screen_goes_on_from() {
    let mut screen = fed(5, 2, b"one\r\nabcdefghijkl");
    assert_eq!(as_rows(screen.lift()), [Row::from("one")]);
    assert_eq!(
        screen.above(10),
        [Row::from("abcde").wrapping()],
        "as a lifted row is given: its blanks kept, and said to go on"
    );
    assert_eq!(
        screen.rows(),
        [Row::from("fghij").wrapping(), Row::from("kl")]
    );
}

// The alternate screen keeps no row, and what waits above the main
// one is not above it.
#[test]
fn nothing_is_above_the_alternate_screen() {
    let mut screen = fed(10, 3, b"1\r\n2\r\n3\r\n4\r\n5");
    drop(happened(&mut screen, b"\x1b[?1049h"));
    drop(happened(&mut screen, &numbered(20)));
    assert_eq!(screen.above(10), []);
    drop(happened(&mut screen, b"\x1b[?1049l"));
    assert_eq!(screen.above(10), [Row::from("1"), Row::from("2")]);
}

// Lines on a screen of three rows: all but the last two have left
// its top, and the cursor is on a row of its own under them.
const ON_SCREEN: usize = 2;

#[test]
fn a_screen_nobody_lifts_from_counts_the_rows_that_went_past_its_bound() {
    const LINES: usize = 2_500;
    let mut screen = screen(10, 3);
    assert_eq!(screen.lost(), 0);
    // Rows are said to wait before the bound is reached, as soon
    // as what is fed could reach it.
    let _waits = fed_and_not_lifted(&mut screen, &numbered(KEPT));
    assert_eq!(screen.lost(), 0, "the bound holds them all yet");
    let waits = fed_and_not_lifted(&mut screen, &numbered(LINES - KEPT));
    assert!(waits > 0, "rows were said to wait before any went");
    assert_eq!(screen.above(usize::MAX).len(), KEPT);
    assert_eq!(screen.lost(), LINES - ON_SCREEN - KEPT);
}

#[test]
fn a_screen_lifted_from_each_time_rows_wait_loses_none() {
    const LINES: usize = 9_000;
    let mut screen = screen(10, 3);
    let (rows, waits) = lifted_when_told(&mut screen, &[&numbered(LINES)]);
    assert!(waits > 0);
    assert_eq!(rows.len(), LINES - ON_SCREEN);
    assert_eq!(screen.lost(), 0);
}

// The rows a new size moves past the bound are given to whoever
// told it the size: none of them is lost, whatever becomes of them.
#[test]
fn the_rows_a_new_size_gives_are_not_counted_as_lost() {
    let mut screen = screen(10, 3);
    let _waits = fed_and_not_lifted(&mut screen, &numbered(KEPT));
    assert_eq!(screen.lost(), 0);
    let given = screen.resize(GridSize {
        columns: 2,
        rows: 3,
    });
    assert!(!given.is_empty(), "narrower, the rows above are more");
    assert_eq!(screen.lost(), 0);
}
