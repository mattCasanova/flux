use flux_math::{RowPart, RowsUp};
use flux_paneframe::{Mouse, PaneFrame, Screen, Through};
use flux_terminal::{Terminal, TerminalSetup};

use crate::helpers::{palette, size, terminal};

// Five lines on a screen of three rows: 1 and 2 are kept above it,
// and the cursor is after the 5, on the last row.
fn five_lines() -> Terminal {
    let mut terminal = terminal(size(20, 3));
    assert_eq!(terminal.feed(b"1\r\n2\r\n3\r\n4\r\n5"), b"");
    let _first = terminal.latest();
    terminal
}

fn up(terminal: &mut Terminal, rows: f32) -> Option<PaneFrame> {
    terminal.scroll(RowsUp::new(rows));
    terminal.latest().frame
}

// What a frame shows, a row a text, and its cursor's column and row
// where it has one.
type Shown = (Vec<String>, Option<(u16, u16)>);

fn shown(frame: &PaneFrame) -> Shown {
    let texts = frame
        .rows()
        .iter()
        .map(|row| row.cells().iter().map(|cell| cell.character()).collect())
        .collect();
    let cursor = frame.cursor().map(|cursor| (cursor.column(), cursor.row()));
    (texts, cursor)
}

fn moved(terminal: &mut Terminal, rows: f32) -> Shown {
    shown(&up(terminal, rows).expect("a frame after a scroll that moved the view"))
}

fn rows_and<const N: usize>(texts: [&str; N], cursor: Option<(u16, u16)>) -> Shown {
    (texts.into_iter().map(str::to_owned).collect(), cursor)
}

// A frame after something is fed that changes nothing shown.
fn after_a_feed(terminal: &mut Terminal, bytes: &[u8]) -> Shown {
    assert_eq!(terminal.feed(bytes), b"");
    shown(&terminal.latest().frame.expect("a frame after a feed"))
}

const AT_REST: [&str; 3] = ["3", "4", "5"];

#[test]
fn scrolling_up_shows_the_lines_kept_above_the_screen() {
    let mut terminal = five_lines();
    assert_eq!(
        moved(&mut terminal, 1.0),
        rows_and(["2", "3", "4"], None),
        "the cursor's row is out of view"
    );
    assert_eq!(moved(&mut terminal, 1.0), rows_and(["1", "2", "3"], None));
}

#[test]
fn a_view_between_two_rows_holds_one_row_more_and_says_how_much_of_its_first_is_off() {
    let mut terminal = five_lines();
    let frame = up(&mut terminal, 0.25).expect("the view moved");
    assert_eq!(frame.scrolled_off(), RowPart::new(0.75));
    assert_eq!(
        shown(&frame),
        rows_and(["2", "3", "4", "5"], Some((1, 3))),
        "a quarter of the 2 shows, and all but a quarter of the cursor's row"
    );
    let whole = up(&mut terminal, 0.75).expect("the view moved");
    assert_eq!(whole.scrolled_off(), RowPart::NONE);
    assert_eq!(shown(&whole), rows_and(["2", "3", "4"], None));
    let further = up(&mut terminal, 0.5).expect("the view moved");
    assert_eq!(further.scrolled_off(), RowPart::new(0.5));
    assert_eq!(shown(&further), rows_and(["1", "2", "3", "4"], None));
}

#[test]
fn the_view_stops_at_the_oldest_row_with_none_of_it_off() {
    let mut terminal = five_lines();
    let top = up(&mut terminal, 7.5).expect("the view moved");
    assert_eq!(top.scrolled_off(), RowPart::NONE);
    assert_eq!(shown(&top), rows_and(["1", "2", "3"], None));
    assert_eq!(up(&mut terminal, 1.0), None, "there is no further up");
    assert_eq!(up(&mut terminal, 0.25), None);
}

#[test]
fn scrolling_down_to_the_rest_or_past_it_is_at_rest_again() {
    let mut terminal = five_lines();
    let _up = moved(&mut terminal, 2.0);
    assert_eq!(moved(&mut terminal, -1.0), rows_and(["2", "3", "4"], None));
    assert_eq!(
        moved(&mut terminal, -50.0),
        rows_and(AT_REST, Some((1, 2))),
        "past the rest is the rest"
    );
    assert_eq!(up(&mut terminal, -1.0), None, "and no further down");
    assert_eq!(
        after_a_feed(&mut terminal, b"\r\n6"),
        rows_and(["4", "5", "6"], Some((1, 2))),
        "at rest it follows what is written"
    );
}

#[test]
fn a_view_under_a_whole_row_above_the_rest_comes_to_rest_when_scrolled_down_that_far() {
    let mut terminal = five_lines();
    let _up = moved(&mut terminal, 0.5);
    let rest = up(&mut terminal, -0.5).expect("the view moved");
    assert_eq!(rest.scrolled_off(), RowPart::NONE);
    assert_eq!(shown(&rest), rows_and(AT_REST, Some((1, 2))));
}

// Tenths and thirds of a row are no f32s, and a trackpad sends its
// points over the cell's height, which are such parts. Up by them
// and down again must come to rest, and not to a hair above it:
// such a view is drawn as at rest and follows nothing written.
#[test]
fn parts_of_a_row_that_do_not_add_up_in_an_f32_still_come_to_rest() {
    let mut terminal = five_lines();
    for _ in 0_u8..3 {
        let _up = moved(&mut terminal, 0.1);
    }
    let rest = up(&mut terminal, -0.3).expect("the view moved");
    assert_eq!(rest.scrolled_off(), RowPart::NONE);
    assert_eq!(shown(&rest), rows_and(AT_REST, Some((1, 2))));
    assert_eq!(up(&mut terminal, -1.0), None, "it is at rest");
    assert_eq!(
        after_a_feed(&mut terminal, b"\r\n6"),
        rows_and(["4", "5", "6"], Some((1, 2))),
        "and follows what is written"
    );
}

#[test]
fn three_thirds_of_a_row_are_a_row_and_three_back_are_the_rest() {
    let mut terminal = five_lines();
    let third = 1.0 / 3.0;
    let _one = moved(&mut terminal, third);
    let _two = moved(&mut terminal, third);
    let a_row_up = up(&mut terminal, third).expect("the view moved");
    assert_eq!(a_row_up.scrolled_off(), RowPart::NONE, "a whole row up");
    assert_eq!(shown(&a_row_up), rows_and(["2", "3", "4"], None));
    let _one_back = moved(&mut terminal, -third);
    let _two_back = moved(&mut terminal, -third);
    let rest = up(&mut terminal, -third).expect("the view moved");
    assert_eq!(rest.scrolled_off(), RowPart::NONE);
    assert_eq!(shown(&rest), rows_and(AT_REST, Some((1, 2))));
    assert_eq!(
        after_a_feed(&mut terminal, b"\r\n6"),
        rows_and(["4", "5", "6"], Some((1, 2))),
        "at rest, it follows what is written"
    );
}

// A cell 17 points tall, and a trackpad that sends whole points.
#[test]
fn a_trackpads_points_up_and_the_same_points_down_are_the_rest() {
    let mut terminal = five_lines();
    let points = [3.0, 7.0, 1.0, 11.0, 5.0, 2.0];
    for point in points {
        let _up = moved(&mut terminal, point / 17.0);
    }
    for point in points {
        terminal.scroll(RowsUp::new(-point / 17.0));
    }
    let rest = terminal.latest().frame.expect("the view moved");
    assert_eq!(rest.scrolled_off(), RowPart::NONE);
    assert_eq!(shown(&rest), rows_and(AT_REST, Some((1, 2))));
    assert_eq!(up(&mut terminal, -1.0), None, "it is at rest");
}

#[test]
fn a_scroll_that_moves_nothing_gives_no_frame() {
    let mut terminal = five_lines();
    assert_eq!(up(&mut terminal, -3.0), None, "down from the rest");
    assert_eq!(up(&mut terminal, 0.0), None, "no way at all");
    let mut short = crate::helpers::terminal(size(20, 3));
    assert_eq!(short.feed(b"1\r\n2"), b"");
    let _first = short.latest();
    assert_eq!(up(&mut short, 1.0), None, "all there is is in view");
}

// The place is a line's, so what is in view stays while lines are
// written under it.
#[test]
fn a_scrolled_view_shows_the_same_rows_while_its_program_writes_on() {
    let mut terminal = five_lines();
    assert_eq!(moved(&mut terminal, 2.0), rows_and(["1", "2", "3"], None));
    assert_eq!(
        after_a_feed(&mut terminal, b"\r\n6\r\n7\r\n8\r\n9"),
        rows_and(["1", "2", "3"], None)
    );
    assert_eq!(moved(&mut terminal, -4.0), rows_and(["5", "6", "7"], None));
    assert_eq!(
        moved(&mut terminal, -2.0),
        rows_and(["7", "8", "9"], Some((1, 2)))
    );
}

#[test]
fn put_back_at_rest_the_view_shows_the_newest_rows_and_follows() {
    let mut terminal = five_lines();
    let _up = moved(&mut terminal, 2.0);
    assert_eq!(terminal.feed(b"\r\n6"), b"");
    let _still_up = terminal.latest();
    terminal.rest();
    let frame = terminal.latest().frame.expect("a frame once at rest");
    assert_eq!(shown(&frame), rows_and(["4", "5", "6"], Some((1, 2))));
    terminal.rest();
    assert_eq!(terminal.latest().frame, None, "it was at rest");
}

// What a program erased is under the floor: a view at rest does not
// show it, and a scroll reaches it.
#[test]
fn scrolling_reaches_the_lines_under_the_floor() {
    let mut terminal = five_lines();
    assert_eq!(
        after_a_feed(&mut terminal, b"\x1b[H\x1b[2J$ "),
        rows_and(["$", "", ""], Some((2, 0)))
    );
    assert_eq!(
        moved(&mut terminal, 1.0),
        rows_and(["5", "$", ""], Some((2, 1))),
        "the column ends with the prompt, and the pane is empty under it"
    );
    assert_eq!(moved(&mut terminal, 2.0), rows_and(["3", "4", "5"], None));
    assert_eq!(moved(&mut terminal, 9.0), rows_and(["1", "2", "3"], None));
    assert_eq!(
        moved(&mut terminal, -9.0),
        rows_and(["$", "", ""], Some((2, 0))),
        "the rest is at the floor"
    );
}

#[test]
fn a_view_under_the_floor_stays_there_while_lines_are_written_over_it() {
    let mut terminal = five_lines();
    let _erased = after_a_feed(&mut terminal, b"\x1b[H\x1b[2Ja");
    assert_eq!(
        moved(&mut terminal, 2.0),
        rows_and(["4", "5", "a"], Some((1, 2)))
    );
    assert_eq!(
        after_a_feed(&mut terminal, b"\r\nb\r\nc\r\nd"),
        rows_and(["4", "5", "a"], None),
        "the cursor has gone down out of view"
    );
}

#[test]
fn a_wipe_of_the_lines_kept_puts_the_view_at_rest() {
    let mut erased = five_lines();
    let _up = moved(&mut erased, 2.0);
    assert_eq!(
        after_a_feed(&mut erased, b"\x1b[3J"),
        rows_and(AT_REST, Some((1, 2)))
    );
    assert_eq!(up(&mut erased, 1.0), None, "nothing is kept to scroll to");

    let mut reset = five_lines();
    let _up_too = moved(&mut reset, 2.0);
    assert_eq!(
        after_a_feed(&mut reset, b"\x1bc"),
        rows_and(["", "", ""], Some((0, 0)))
    );
}

// Cells into its line, so the view's top is in the same text at any
// width.
#[test]
fn a_new_width_keeps_the_view_on_its_line() {
    let mut terminal = terminal(size(10, 3));
    assert_eq!(
        terminal.feed(b"abcdefghijklmnopqrstuvwxyz\r\n1\r\n2\r\n3\r\n4"),
        b""
    );
    let _first = terminal.latest();
    assert_eq!(
        moved(&mut terminal, 3.0),
        rows_and(["klmnopqrst", "uvwxyz", "1"], None)
    );
    terminal.resize(size(5, 3));
    let narrow = terminal.latest().frame.expect("a frame after a new size");
    assert_eq!(shown(&narrow), rows_and(["klmno", "pqrst", "uvwxy"], None));
    terminal.resize(size(13, 3));
    let wide = terminal.latest().frame.expect("a frame after a new size");
    assert_eq!(
        shown(&wide),
        rows_and(["abcdefghijklm", "nopqrstuvwxyz", "1"], None),
        "the row that holds where the view's top was"
    );
    terminal.resize(size(10, 3));
    let back = terminal.latest().frame.expect("a frame after a new size");
    assert_eq!(shown(&back), rows_and(["klmnopqrst", "uvwxyz", "1"], None));
}

// A taller screen has room for what the view was scrolled to see:
// its place is no longer above where the view rests.
#[test]
fn a_view_whose_place_a_taller_pane_shows_at_rest_is_at_rest() {
    let mut terminal = five_lines();
    let _up = moved(&mut terminal, 1.0);
    terminal.resize(size(20, 5));
    let frame = terminal.latest().frame.expect("a frame after a new size");
    assert_eq!(
        shown(&frame),
        rows_and(["1", "2", "3", "4", "5"], Some((1, 4)))
    );
    assert_eq!(
        after_a_feed(&mut terminal, b"\r\n6"),
        rows_and(["2", "3", "4", "5", "6"], Some((1, 4))),
        "and follows"
    );
}

#[test]
fn a_view_in_a_line_that_went_past_the_budget_is_at_the_oldest_line_kept() {
    let setup = TerminalSetup::new(palette()).with_scrollback_lines(3);
    let mut terminal = Terminal::new(size(20, 3), setup);
    assert_eq!(terminal.feed(b"1\r\n2\r\n3\r\n4\r\n5"), b"");
    let _first = terminal.latest();
    assert_eq!(moved(&mut terminal, 2.0), rows_and(["1", "2", "3"], None));
    assert_eq!(
        after_a_feed(&mut terminal, b"\r\n6\r\n7\r\n8\r\n9"),
        rows_and(["4", "5", "6"], None),
        "of 1 to 6 the last three are kept"
    );
    assert_eq!(up(&mut terminal, 1.0), None, "which is the top");
}

// The start of a line that goes on onto the screen waits above it,
// and is not kept yet: it is scrolled to all the same.
#[test]
fn scrolling_reaches_the_rows_that_wait_above_the_screen() {
    let mut terminal = terminal(size(5, 2));
    assert_eq!(terminal.feed(b"one\r\nabcdefghijklmno"), b"");
    let _first = terminal.latest();
    assert_eq!(
        moved(&mut terminal, 1.0),
        rows_and(["abcde", "fghij"], None)
    );
    assert_eq!(moved(&mut terminal, 1.0), rows_and(["one", "abcde"], None));
    assert_eq!(
        after_a_feed(&mut terminal, b"pqrst\r\nend"),
        rows_and(["one", "abcde"], None),
        "and the view stays on it once it is kept"
    );
    assert_eq!(
        moved(&mut terminal, -1.0),
        rows_and(["abcde", "fghij"], None)
    );
}

#[test]
fn the_alternate_screen_is_not_scrolled_and_the_view_is_where_it_was_once_it_is_gone() {
    let mut terminal = five_lines();
    let _up = moved(&mut terminal, 2.0);
    assert_eq!(
        after_a_feed(&mut terminal, b"\x1b[?1049h\x1b[Halt"),
        rows_and(["alt", "", ""], Some((3, 0)))
    );
    assert_eq!(up(&mut terminal, 1.0), None, "it has nothing above it");
    assert_eq!(up(&mut terminal, -1.0), None);
    assert_eq!(
        after_a_feed(&mut terminal, b"\x1b[?1049l"),
        rows_and(["1", "2", "3"], None)
    );
}

// Typing in a program on the alternate screen is typing: the main
// screen's view is at rest once that program has gone.
#[test]
fn a_view_put_at_rest_behind_the_alternate_screen_is_at_rest_once_it_is_gone() {
    let mut terminal = five_lines();
    let _up = moved(&mut terminal, 2.0);
    let _alternate = after_a_feed(&mut terminal, b"\x1b[?1049h");
    terminal.rest();
    assert_eq!(
        terminal.latest().frame,
        None,
        "the screen in front is as it was"
    );
    assert_eq!(
        after_a_feed(&mut terminal, b"\x1b[?1049l"),
        rows_and(AT_REST, Some((1, 2)))
    );
}

#[test]
fn every_take_says_which_screen_is_in_front_and_what_was_asked_of_the_mouse_and_the_wheel() {
    let mut terminal = five_lines();
    let start = terminal.latest().modes;
    assert_eq!(start.in_front, Screen::Main);
    assert_eq!(start.mouse, Mouse::NotAsked);
    assert!(start.alternate_scroll, "on where no program said");
    assert_eq!(terminal.feed(b"\x1b[?1049h\x1b[?1000h\x1b[?1007l"), b"");
    let asked = terminal.latest().modes;
    assert_eq!(asked.in_front, Screen::Alternate);
    assert_eq!((asked.mouse, asked.mouse_sgr), (Mouse::Presses, false));
    assert!(!asked.alternate_scroll);
}

// For a bar at its pane's edge. Five lines, of which a view at rest has two
// above it.
#[test]
fn a_view_scrolled_says_how_far_through_the_lines_it_is_and_one_at_rest_says_nothing() {
    let mut terminal = five_lines();
    let through = |above| {
        Some(Through {
            above,
            at_rest: 2,
            lines: 5,
        })
    };
    let one_up = up(&mut terminal, 1.0).expect("the view moved");
    assert_eq!(one_up.through(), through(1));
    let at_the_top = up(&mut terminal, 5.0).expect("the view moved");
    assert_eq!(at_the_top.through(), through(0));
    let at_rest = up(&mut terminal, -50.0).expect("the view moved");
    assert_eq!(at_rest.through(), None);
    assert_eq!(terminal.feed(b"\x1b[?1049h"), b"");
    let alternate = terminal.latest().frame.expect("another screen");
    assert_eq!(alternate.through(), None, "nothing is kept behind it");
}
