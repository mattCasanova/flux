//! The text on the live screen as an accessibility client reads it:
//! rows of text, long lines whole, and the caret as a count of
//! characters, where the next character typed goes.

use super::*;

/// A terminal `cols` wide and `rows` high, `bytes` fed to it.
fn fed(cols: usize, rows: usize, bytes: &[u8]) -> TerminalState {
    let mut state = TerminalState::new(cols, rows, 100, ResolvedTheme::default());
    state.feed(bytes);
    state
}

fn text(lines: &[&str], cursor: (usize, usize)) -> ScreenText {
    ScreenText {
        lines: lines.iter().map(ToString::to_string).collect(),
        cursor,
    }
}

/// Trailing blanks are cut, a row of blanks only is an empty line,
/// and the blanks before the cursor stay: the caret sits after them.
#[test]
fn trailing_blanks_go_but_those_before_the_cursor() {
    let state = fed(12, 4, b"ls -l   \r\n    \r\n$ ");
    assert_eq!(state.screen_text(), text(&["ls -l", "", "$ ", ""], (2, 2)));
}

/// The caret counts characters, not cells or UTF-16 units: a wide
/// character is two cells and one character, its second cell is left
/// out, and an emoji (two UTF-16 units) is one character too.
#[test]
fn the_cursor_counts_characters_not_cells() {
    let state = fed(10, 2, "日本x".as_bytes());
    assert_eq!(state.screen_text(), text(&["日本x", ""], (0, 3)));
    let state = fed(10, 1, "😀ab".as_bytes());
    assert_eq!(state.screen_text(), text(&["😀ab"], (0, 3)));
}

/// Hidden text (SGR 8) is there, and reads as blanks.
#[test]
fn hidden_text_reads_as_blanks() {
    let state = fed(20, 2, b"pw \x1b[8msecret\x1b[0m ok");
    assert_eq!(state.screen_text(), text(&["pw        ok", ""], (0, 12)));
}

/// An accent written after its letter stays with it.
#[test]
fn an_accent_stays_with_its_letter() {
    let state = fed(10, 1, "cafe\u{301}!".as_bytes());
    assert_eq!(state.screen_text(), text(&["cafe\u{301}!"], (0, 6)));
}

/// A long line the terminal wrapped is one line, the blank at a wrap
/// kept, and the cursor counts from the start of the whole line.
#[test]
fn a_wrapped_line_is_one_line() {
    let state = fed(5, 4, b"abcd efgh ij\r\nnext");
    assert_eq!(state.screen_text(), text(&["abcd efgh ij", "next"], (1, 4)));
    let state = fed(5, 4, b"hello world");
    assert_eq!(state.screen_text(), text(&["hello world", ""], (0, 11)));
}

/// A character that fills a row leaves alacritty's cursor on it, the
/// wrap held until the next comes: the caret is after it, where that
/// next one goes. It lands there, on the same line.
#[test]
fn after_a_full_row_the_caret_is_after_its_last_character() {
    let mut state = fed(5, 3, b"hello");
    assert_eq!(state.screen_text(), text(&["hello", "", ""], (0, 5)));
    state.feed(b"w");
    assert_eq!(state.screen_text(), text(&["hellow", ""], (0, 6)));

    let state = fed(5, 3, b"abcdefghij");
    assert_eq!(state.screen_text(), text(&["abcdefghij", ""], (0, 10)));
}

/// A wide character that ends on the last column leaves the cursor
/// on its second cell, which is no character: the caret is after the
/// wide one, at the end of the line and no further.
#[test]
fn after_a_row_a_wide_character_fills_the_caret_is_at_its_end() {
    let state = fed(5, 2, "abc日".as_bytes());
    assert_eq!(state.screen_text(), text(&["abc日", ""], (0, 4)));
}

/// A wide character that does not fit at the end of a row goes to
/// the next; the cell it left empty is not a blank in the line.
#[test]
fn the_cell_a_wide_character_left_is_not_text() {
    let state = fed(5, 2, "abcd日x".as_bytes());
    assert_eq!(state.screen_text(), text(&["abcd日x"], (0, 6)));
}

/// Scrolled up or not, what is read is the live screen and the caret
/// in it: where a key or a paste lands.
#[test]
fn scrolling_does_not_change_what_is_read() {
    let mut state = fed(8, 3, b"");
    for i in 0..10 {
        state.feed(format!("w{i}\r\n").as_bytes());
    }
    state.feed(b"$ ");
    let live = text(&["w8", "w9", "$ "], (2, 2));
    assert_eq!(state.screen_text(), live);
    for lines in [1, 4, 8] {
        state.scroll_lines(lines);
        assert!(state.display_offset() > 0, "scrolled by {lines}");
        assert_eq!(state.screen_text(), live, "scrolled by {lines}");
        state.scroll_lines(-lines);
    }
}

/// A long line pushed down until it is cut by the bottom of the
/// screen ends there: the rest of it went off the screen, and what is
/// on it is not lost.
#[test]
fn a_line_cut_by_the_bottom_of_the_screen_ends_there() {
    let mut state = fed(5, 3, b"one\r\naaaaabbbbb");
    assert_eq!(state.screen_text(), text(&["one", "aaaaabbbbb"], (1, 10)));
    // Scroll the screen's rows down one (SD): the long line's first
    // row is now the last.
    state.feed(b"\x1b[1T");
    assert_eq!(state.screen_text(), text(&["", "one", "aaaaa"], (2, 5)));
}

/// While a full-screen program is up its screen is read; once it
/// leaves, the shell's again, with the cursor where it was.
#[test]
fn the_alternate_screen_is_read_while_it_is_up() {
    let mut state = fed(10, 3, b"$ vim");
    state.feed(b"\x1b[?1049h\x1b[Hfile text");
    assert_eq!(state.screen_text(), text(&["file text", "", ""], (0, 9)));
    state.feed(b"\x1b[?1049l");
    assert_eq!(state.screen_text(), text(&["$ vim", "", ""], (0, 5)));
}

/// A program that hides the cursor still has one: the caret is where
/// it stands.
#[test]
fn a_hidden_cursor_is_still_the_caret() {
    let state = fed(10, 2, b"ab\x1b[?25l");
    assert_eq!(state.screen_text(), text(&["ab", ""], (0, 2)));
}
