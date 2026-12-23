use flux_cells::Row;
use flux_math::GridSize;
use flux_screenbuffer::{Screen, ScreenBuffer};

use crate::helpers::{characters, happened, screen, text};

fn fed(columns: u16, rows: u16, bytes: &[u8]) -> ScreenBuffer {
    let mut screen = screen(columns, rows);
    assert_eq!(happened(&mut screen, bytes), []);
    screen
}

#[test]
fn a_new_screen_has_a_row_for_each_of_its_rows_and_nothing_in_any() {
    let screen = screen(80, 24);
    assert_eq!(
        screen.size(),
        GridSize {
            columns: 80,
            rows: 24
        }
    );
    assert_eq!(screen.rows(), vec![Row::default(); 24]);
    assert_eq!(screen.in_front(), Screen::Main);
}

#[test]
fn plain_text_is_on_the_first_row_a_cell_a_character() {
    let screen = fed(20, 3, "ls -l caf\u{e9}".as_bytes());
    assert_eq!(screen.rows()[0], Row::from("ls -l caf\u{e9}"));
    assert_eq!(text(&screen), ["ls -l caf\u{e9}", "", ""]);
}

#[test]
fn a_carriage_return_and_a_line_feed_start_the_next_row() {
    let screen = fed(20, 3, b"one\r\ntwo\nthree\rTH");
    assert_eq!(
        text(&screen),
        ["one", "two", "TH three"],
        "a line feed alone keeps the column"
    );
}

#[test]
fn a_cursor_move_puts_the_next_text_at_its_row_and_column() {
    let screen = fed(20, 4, b"\x1b[3;5Hhere\x1b[1;2Hup");
    assert_eq!(text(&screen), [" up", "", "    here", ""]);
}

#[test]
fn an_erase_takes_the_cells_it_names_and_leaves_the_rest() {
    let to_the_end = fed(20, 2, b"abcdef\x1b[1;4H\x1b[K");
    assert_eq!(text(&to_the_end)[0], "abc");
    let to_the_start = fed(20, 2, b"abcdef\x1b[1;4H\x1b[1K");
    assert_eq!(text(&to_the_start)[0], "    ef");
    let some = fed(20, 2, b"abcdef\x1b[1;2H\x1b[2X");
    assert_eq!(text(&some)[0], "a  def");
    let below = fed(20, 3, b"one\r\ntwo\r\nthree\x1b[2;2H\x1b[J");
    assert_eq!(text(&below), ["one", "t", ""]);
}

#[test]
fn text_past_the_last_column_goes_on_at_the_start_of_the_next_row() {
    let screen = fed(5, 3, b"abcdefg");
    assert_eq!(text(&screen), ["abcde", "fg", ""]);
}

#[test]
fn text_that_just_fills_a_row_does_not_start_the_next_until_more_comes() {
    let mut screen = fed(5, 3, b"abcde");
    assert_eq!(text(&screen), ["abcde", "", ""]);
    assert_eq!(happened(&mut screen, b"\rAB"), []);
    assert_eq!(
        text(&screen),
        ["ABcde", "", ""],
        "the cursor was still on it"
    );
}

#[test]
fn text_past_the_last_row_pushes_the_first_row_off_the_top_and_it_is_not_kept() {
    let mut screen = fed(10, 3, b"one\r\ntwo\r\nthree\r\nfour");
    assert_eq!(text(&screen), ["two", "three", "four"]);
    screen.resize(GridSize {
        columns: 10,
        rows: 5,
    });
    assert_eq!(
        text(&screen),
        ["two", "three", "four", "", ""],
        "nothing comes back onto a taller screen"
    );
}

// The library writes a wide character in its first column and a
// blank after it, so each cell is still its own column.
#[test]
fn a_wide_character_is_in_its_first_cell_with_a_blank_in_its_second() {
    let screen = fed(10, 2, "a\u{6f22}\u{5b57}b".as_bytes());
    assert_eq!(
        characters(&screen, 0),
        ['a', '\u{6f22}', ' ', '\u{5b57}', ' ', 'b']
    );
}

#[test]
fn a_wide_character_with_one_column_left_starts_the_next_row() {
    let screen = fed(4, 2, "abc\u{6f22}d".as_bytes());
    assert_eq!(characters(&screen, 0), ['a', 'b', 'c']);
    assert_eq!(characters(&screen, 1), ['\u{6f22}', ' ', 'd']);
}

// A cell holds one character today, so a mark that combines with a
// letter is not in the row: it takes no column, and the letter after
// is in the next cell.
#[test]
fn a_combining_mark_takes_no_column_and_is_not_in_the_row_yet() {
    let screen = fed(10, 2, "e\u{301}x".as_bytes());
    assert_eq!(characters(&screen, 0), ['e', 'x']);
}

#[test]
fn a_tab_is_blank_cells_up_to_the_next_stop() {
    let screen = fed(20, 2, b"a\tb");
    assert_eq!(text(&screen)[0], "a       b");
}

#[test]
fn a_row_ends_at_its_last_cell_that_is_not_blank() {
    let screen = fed(20, 2, b"a  b   \r\n    ");
    assert_eq!(screen.rows()[0], Row::from("a  b"));
    assert_eq!(screen.rows()[1], Row::default());
}

#[test]
fn a_screen_told_a_new_size_is_that_size_and_has_that_many_rows() {
    let mut screen = fed(20, 4, b"one\r\ntwo");
    let larger = GridSize {
        columns: 30,
        rows: 6,
    };
    screen.resize(larger);
    assert_eq!(screen.size(), larger);
    assert_eq!(text(&screen), ["one", "two", "", "", "", ""]);
    let smaller = GridSize {
        columns: 12,
        rows: 2,
    };
    screen.resize(smaller);
    assert_eq!(screen.size(), smaller);
    assert_eq!(text(&screen), ["one", "two"]);
}

// The library's own resize, until a step of its own. A line that
// was wrapped is one line again on a wider main screen.
#[test]
fn a_wider_main_screen_joins_a_line_that_was_wrapped() {
    let mut screen = fed(5, 3, b"abcdefg");
    assert_eq!(text(&screen), ["abcde", "fg", ""]);
    screen.resize(GridSize {
        columns: 10,
        rows: 3,
    });
    assert_eq!(text(&screen), ["abcdefg", "", ""]);
}

// A line too long for a narrower main screen is wrapped again, and
// the library makes room for its new rows at the top, never in the
// blank rows below: with no rows kept off the screen, what goes off
// the top is gone, and a wider screen does not bring it back.
#[test]
fn a_narrower_main_screen_wraps_a_line_again_and_loses_what_that_pushes_off_the_top() {
    let mut screen = fed(10, 4, b"abcdefghij");
    screen.resize(GridSize {
        columns: 4,
        rows: 4,
    });
    assert_eq!(text(&screen), ["ij", "", "", ""]);
    screen.resize(GridSize {
        columns: 10,
        rows: 4,
    });
    assert_eq!(text(&screen), ["ij", "", "", ""]);
}

#[test]
fn a_narrower_alternate_screen_is_cut_and_not_wrapped() {
    let mut screen = screen(10, 4);
    let _switched = happened(&mut screen, b"\x1b[?1049h\x1b[Habcdefghij");
    screen.resize(GridSize {
        columns: 4,
        rows: 4,
    });
    assert_eq!(text(&screen), ["abcd", "", "", ""]);
    screen.resize(GridSize {
        columns: 10,
        rows: 4,
    });
    assert_eq!(text(&screen), ["abcd", "", "", ""]);
}

#[test]
fn a_shorter_screen_keeps_the_cursors_row_and_loses_rows_off_the_top() {
    let mut screen = fed(10, 4, b"one\r\ntwo\r\nthree\r\nfour");
    screen.resize(GridSize {
        columns: 10,
        rows: 2,
    });
    assert_eq!(text(&screen), ["three", "four"]);
}

// A pane may be one cell wide and the library may not: it needs two
// columns for a wide character.
#[test]
fn a_size_under_the_librarys_least_is_held_at_two_columns_and_one_row() {
    let least = GridSize {
        columns: 2,
        rows: 1,
    };
    let none = GridSize {
        columns: 0,
        rows: 0,
    };
    let mut made_small = ScreenBuffer::new(none);
    assert_eq!(made_small.size(), least);
    assert_eq!(happened(&mut made_small, "a\u{6f22}b".as_bytes()), []);
    assert_eq!(made_small.rows().len(), 1);
    let mut screen = screen(20, 4);
    screen.resize(GridSize {
        columns: 1,
        rows: 0,
    });
    assert_eq!(screen.size(), least);
    assert_eq!(screen.rows().len(), 1);
}

// Whoever tells a PTY its size asks the screen what it took.
#[test]
fn a_screen_made_or_told_one_by_one_says_the_two_by_one_it_really_is() {
    let one = GridSize {
        columns: 1,
        rows: 1,
    };
    let really = GridSize {
        columns: 2,
        rows: 1,
    };
    let made = ScreenBuffer::new(one);
    assert_eq!(made.size(), really);
    assert_eq!(made.rows().len(), 1);
    let mut told = screen(80, 24);
    told.resize(one);
    assert_eq!(told.size(), really);
    assert_eq!(happened(&mut told, b"ab"), []);
    assert_eq!(text(&told), ["ab"], "and it holds two columns");
}

// Whoever runs a shell hands its screen to the shell's own thread.
#[test]
fn a_screen_can_be_handed_to_another_thread() {
    fn handed_over<T: Send>() {}
    handed_over::<ScreenBuffer>();
}
