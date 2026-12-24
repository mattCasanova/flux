use flux_cells::{Cursor, CursorShape};
use flux_math::GridSize;
use flux_screenbuffer::{Happened, Screen, ScreenBuffer};

use crate::helpers::{happened, screen, text, told};

fn fed(columns: u16, rows: u16, bytes: &[u8]) -> ScreenBuffer {
    let mut screen = screen(columns, rows);
    let _told = happened(&mut screen, bytes);
    screen
}

#[test]
fn a_new_screen_s_cursor_is_at_its_top_left_shown_with_no_shape_asked_for() {
    assert_eq!(screen(80, 24).cursor(), Cursor::at(0, 0));
}

#[test]
fn after_text_the_cursor_is_on_the_cell_the_next_character_goes_in() {
    assert_eq!(fed(20, 4, b"$ ls").cursor(), Cursor::at(4, 0));
    assert_eq!(fed(20, 4, b"one\r\ntwo\r\n$ ").cursor(), Cursor::at(2, 2));
    assert_eq!(
        fed(20, 4, "caf\u{e9}".as_bytes()).cursor(),
        Cursor::at(4, 0),
        "a character, not a byte, is a column"
    );
}

// `CSI row ; column H` counts each from 1.
#[test]
fn a_move_puts_the_cursor_at_its_row_and_column_and_writes_nothing() {
    let screen = fed(20, 4, b"\x1b[3;5H");
    assert_eq!(screen.cursor(), Cursor::at(4, 2));
    assert_eq!(text(&screen), ["", "", "", ""]);
    assert_eq!(fed(20, 4, b"abc\x1b[H").cursor(), Cursor::at(0, 0));
    assert_eq!(fed(20, 4, b"abc\x1b[2D").cursor(), Cursor::at(1, 0));
    assert_eq!(fed(20, 4, b"\x1b[2B\x1b[7C").cursor(), Cursor::at(7, 2));
}

#[test]
fn a_move_past_the_screen_s_edge_stops_at_its_last_column_and_row() {
    assert_eq!(fed(20, 4, b"\x1b[99;99H").cursor(), Cursor::at(19, 3));
}

// The library's place for a cursor that is to wrap: the row is full
// and the cursor is still on its last column, where the last
// character is, until the next character takes it to the next row.
#[test]
fn after_a_full_row_the_cursor_is_on_the_last_column_until_more_comes() {
    let mut screen = fed(5, 3, b"abcde");
    assert_eq!(screen.cursor(), Cursor::at(4, 0));
    assert_eq!(happened(&mut screen, b"f"), []);
    assert_eq!(screen.cursor(), Cursor::at(1, 1));
    assert_eq!(text(&screen), ["abcde", "f", ""]);
}

#[test]
fn output_past_the_screen_s_foot_leaves_the_cursor_on_the_last_row() {
    let screen = fed(10, 3, b"1\r\n2\r\n3\r\n4\r\n$ ");
    assert_eq!(screen.cursor(), Cursor::at(2, 2));
}

#[test]
fn a_program_hides_the_cursor_and_shows_it_again() {
    let mut screen = fed(20, 4, b"ab\x1b[?25l");
    assert_eq!(screen.cursor(), Cursor::at(2, 0).hidden());
    assert_eq!(happened(&mut screen, b"cd"), []);
    assert_eq!(
        screen.cursor(),
        Cursor::at(4, 0).hidden(),
        "hidden, it still moves"
    );
    assert_eq!(happened(&mut screen, b"\x1b[?25h"), []);
    assert_eq!(screen.cursor(), Cursor::at(4, 0));
}

// `CSI n SP q`: 1 and 2 are a block, 3 and 4 an underline, 5 and 6
// a bar, the odd one of each pair blinking. A blinking shape is its
// steady one here.
#[test]
fn a_program_asks_for_each_shape_blinking_or_steady() {
    for (number, shape) in [
        (1_u8, CursorShape::Block),
        (2_u8, CursorShape::Block),
        (3_u8, CursorShape::Underline),
        (4_u8, CursorShape::Underline),
        (5_u8, CursorShape::Bar),
        (6_u8, CursorShape::Bar),
    ] {
        let asking = format!("\x1b[{number} q");
        let screen = fed(20, 4, asking.as_bytes());
        assert_eq!(screen.cursor(), Cursor::at(0, 0).asking(shape), "{number}");
        assert_eq!(text(&screen)[0], "", "the asking writes nothing");
    }
}

#[test]
fn the_shape_asked_for_last_is_the_one_kept() {
    let screen = fed(20, 4, b"\x1b[2 q\x1b[6 q\x1b[4 q");
    assert_eq!(screen.cursor().asked(), Some(CursorShape::Underline));
}

// `CSI 0 SP q`, and the same with no number: the program takes its
// asking back, and the cursor is whatever the settings say.
#[test]
fn a_program_takes_its_asking_back() {
    for back in [&b"\x1b[0 q"[..], b"\x1b[ q"] {
        let mut screen = fed(20, 4, b"\x1b[5 q");
        assert_eq!(screen.cursor().asked(), Some(CursorShape::Bar));
        assert_eq!(happened(&mut screen, back), []);
        assert_eq!(screen.cursor(), Cursor::at(0, 0), "{back:?}");
    }
}

#[test]
fn a_number_that_is_no_shape_changes_nothing() {
    let mut screen = fed(20, 4, b"\x1b[4 q");
    assert_eq!(happened(&mut screen, b"\x1b[7 q\x1b[99 q"), []);
    assert_eq!(screen.cursor().asked(), Some(CursorShape::Underline));
}

// Blinking set by its own mode (`CSI ? 12 h`) asks for no shape,
// and the question of it (`CSI ? 12 $ p`) asks for none either.
#[test]
fn asking_for_a_blinking_cursor_alone_asks_for_no_shape() {
    for blink in [&b"\x1b[?12h"[..], b"\x1b[?12l", b"\x1b[?12$p"] {
        let screen = fed(20, 4, blink);
        assert_eq!(screen.cursor(), Cursor::at(0, 0), "{blink:?}");
    }
    let kept = fed(20, 4, b"\x1b[6 q\x1b[?12h");
    assert_eq!(kept.cursor().asked(), Some(CursorShape::Bar));
}

#[test]
fn a_full_reset_takes_back_the_shape_shows_the_cursor_and_sends_it_home() {
    let mut screen = fed(20, 4, b"abc\r\ndef\x1b[4 q\x1b[?25l");
    assert_eq!(
        screen.cursor(),
        Cursor::at(3, 1).asking(CursorShape::Underline).hidden()
    );
    assert_eq!(happened(&mut screen, b"\x1bc"), [Happened::Reset]);
    assert_eq!(screen.cursor(), Cursor::at(0, 0));
}

// Each screen has its own place. The shape and whether it is shown
// are said once for both, as the library keeps them.
#[test]
fn the_alternate_screen_has_a_cursor_of_its_own_and_the_main_one_s_comes_back() {
    let mut screen = fed(20, 4, b"one\r\n$ vim");
    assert_eq!(screen.cursor(), Cursor::at(5, 1));
    let _switched = happened(&mut screen, b"\x1b[?1049h\x1b[H\x1b[2J\x1b[4;10H");
    assert_eq!(screen.in_front(), Screen::Alternate);
    assert_eq!(screen.cursor(), Cursor::at(9, 3));
    let _back = happened(&mut screen, b"\x1b[?1049l");
    assert_eq!(screen.in_front(), Screen::Main);
    assert_eq!(screen.cursor(), Cursor::at(5, 1));
}

#[test]
fn a_shape_asked_for_on_one_screen_holds_on_the_other() {
    let mut screen = fed(20, 4, b"\x1b[?1049h\x1b[6 q\x1b[?25l");
    let _back = happened(&mut screen, b"\x1b[?1049l");
    assert_eq!(
        screen.cursor(),
        Cursor::at(0, 0).asking(CursorShape::Bar).hidden(),
        "until the program says otherwise"
    );
}

// A taller main screen takes rows back from above and the cursor
// goes down with them; a shorter one lets rows go off its top to
// keep the cursor's row on it.
#[test]
fn a_new_size_keeps_the_cursor_on_its_line() {
    let mut screen = fed(10, 3, b"1\r\n2\r\n3\r\n4\r\n$ ");
    assert_eq!(screen.cursor(), Cursor::at(2, 2));
    drop(screen.resize(GridSize {
        columns: 10,
        rows: 5,
    }));
    assert_eq!(text(&screen), ["1", "2", "3", "4", "$"]);
    assert_eq!(screen.cursor(), Cursor::at(2, 4));
    drop(screen.resize(GridSize {
        columns: 10,
        rows: 2,
    }));
    assert_eq!(text(&screen), ["4", "$"]);
    assert_eq!(screen.cursor(), Cursor::at(2, 1));
}

// A narrower screen wraps the line and makes room at its top: the
// cursor's row stays where it was on the screen, with the end of
// its line on it.
#[test]
fn a_narrower_screen_wraps_the_cursor_s_line_and_the_cursor_with_it() {
    let mut screen = fed(10, 3, b"one\r\nabcdefgh");
    assert_eq!(screen.cursor(), Cursor::at(8, 1));
    drop(screen.resize(GridSize {
        columns: 5,
        rows: 3,
    }));
    assert_eq!(text(&screen), ["abcde", "fgh", ""]);
    assert_eq!(screen.cursor(), Cursor::at(3, 1));
    drop(screen.resize(GridSize {
        columns: 10,
        rows: 3,
    }));
    assert_eq!(text(&screen), ["one", "abcdefgh", ""]);
    assert_eq!(screen.cursor(), Cursor::at(8, 1));
}

#[test]
fn a_screen_made_smaller_than_the_cursor_s_place_keeps_it_on_the_screen() {
    let mut screen = fed(20, 6, b"\x1b[6;20H");
    assert_eq!(screen.cursor(), Cursor::at(19, 5));
    drop(screen.resize(GridSize {
        columns: 8,
        rows: 2,
    }));
    let cursor = screen.cursor();
    assert!(
        cursor.column() < 8 && cursor.row() < 2,
        "{cursor:?} on a screen of 8 by 2"
    );
}

#[test]
fn the_cursor_is_read_at_its_own_byte_while_the_feed_steps() {
    let mut screen = screen(20, 4);
    let mut feed = screen.feed(b"ab\x1b]9;t\x07cd\x1b[2J\x1b[6 q");
    let mut seen = Vec::new();
    while feed.step().is_some() {
        seen.push(feed.screen().cursor());
    }
    drop(feed);
    assert_eq!(seen, [Cursor::at(2, 0), Cursor::at(4, 0)]);
    assert_eq!(screen.cursor(), Cursor::at(4, 0).asking(CursorShape::Bar));
    assert_eq!(told(&mut screen, b"").len(), 0);
}
