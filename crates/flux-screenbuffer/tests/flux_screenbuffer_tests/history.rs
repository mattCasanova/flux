use flux_math::GridSize;
use flux_screenbuffer::ScreenBuffer;

use crate::helpers::{happened, screen, text};

// A prompt, a command, what it printed, and the prompt again, with
// the cursor after it.
const AFTER_LS: &[u8] = b"$ ls\r\na\r\nb\r\nc\r\nd\r\n$ ";

// Six rows of output on a screen of three: three have left its top.
const SIX_LINES: &[u8] = b"1\r\n2\r\n3\r\n4\r\n5\r\n6";

fn fed(columns: u16, rows: u16, bytes: &[u8]) -> ScreenBuffer {
    let mut screen = screen(columns, rows);
    feed(&mut screen, bytes);
    screen
}

fn feed(screen: &mut ScreenBuffer, bytes: &[u8]) {
    drop(happened(screen, bytes));
}

fn resized(screen: &mut ScreenBuffer, columns: u16, rows: u16) -> Vec<String> {
    drop(screen.resize(GridSize { columns, rows }));
    text(screen)
}

// What a screen of three rows shows, made eight rows tall, after six
// lines of output and then `more`.
fn taller_after(more: &[u8]) -> Vec<String> {
    let mut screen = fed(10, 3, SIX_LINES);
    feed(&mut screen, more);
    resized(&mut screen, 10, 8)
}

#[test]
fn a_screen_made_shorter_and_then_taller_shows_its_rows_again() {
    let mut screen = fed(10, 6, AFTER_LS);
    let whole = ["$ ls", "a", "b", "c", "d", "$"];
    assert_eq!(text(&screen), whole);
    assert_eq!(
        resized(&mut screen, 10, 3),
        ["c", "d", "$"],
        "the cursor's row is kept, and rows go off the top"
    );
    assert_eq!(resized(&mut screen, 10, 6), whole);
}

// Rows come back from the top before any blank row is added at the
// foot, so the cursor's row is the last again.
#[test]
fn a_taller_screen_than_there_are_rows_kept_has_its_blank_rows_at_the_foot() {
    let mut screen = fed(10, 6, AFTER_LS);
    let _shorter = resized(&mut screen, 10, 3);
    assert_eq!(
        resized(&mut screen, 10, 9),
        ["$ ls", "a", "b", "c", "d", "$", "", "", ""]
    );
}

// A shorter screen lets rows go off its top only as far as keeps
// the cursor's row on it. The rows under the cursor that no longer
// fit are cut, and the library keeps none of them.
#[test]
fn rows_under_the_cursor_that_a_shorter_screen_cuts_do_not_come_back() {
    let mut screen = fed(
        10,
        6,
        b"one\r\ntwo\r\nthree\r\nfour\r\nfive\r\nsix\x1b[2;1H",
    );
    assert_eq!(resized(&mut screen, 10, 3), ["one", "two", "three"]);
    assert_eq!(
        resized(&mut screen, 10, 6),
        ["one", "two", "three", "", "", ""]
    );
}

#[test]
fn a_screen_made_narrower_and_then_wider_shows_its_lines_as_they_were() {
    let mut screen = fed(10, 4, b"abcdefghij\r\nklmnopqrst\r\nuvwxyz\r\n$ ");
    let whole = ["abcdefghij", "klmnopqrst", "uvwxyz", "$"];
    assert_eq!(text(&screen), whole);
    assert_eq!(
        resized(&mut screen, 4, 4),
        ["st", "uvwx", "yz", "$"],
        "each line is wrapped again, and the rows that makes go off the top"
    );
    assert_eq!(resized(&mut screen, 10, 4), whole);
}

#[test]
fn a_command_typed_at_the_prompt_is_whole_again_after_narrower_and_wider() {
    let mut screen = fed(20, 4, b"$ ls\r\nsrc\r\n$ echo abcdefghijklmnop");
    let whole = ["$ ls", "src", "$ echo abcdefghijklm", "nop"];
    assert_eq!(text(&screen), whole);
    assert_eq!(
        resized(&mut screen, 8, 4),
        ["src", "$ echo a", "bcdefghi", "jklmnop"],
        "the cursor's row is still the last"
    );
    assert_eq!(resized(&mut screen, 20, 4), whole);
    feed(&mut screen, b"q");
    assert_eq!(text(&screen)[3], "nopq", "and the cursor is after it");
}

// The library's own, and no rule of Flux's: its cursor never goes
// above the screen's first row. A wrapped line whose last row is
// the screen's first, with the cursor on it, is joined on a wider
// screen into the row above, which is above the screen, and the
// cursor stays behind on a blank row. The line is kept, and shows
// once the screen is taller.
#[test]
fn a_wrapped_line_under_the_cursor_on_the_first_row_is_left_above_a_wider_screen() {
    let mut screen = fed(10, 4, b"abcdefg");
    assert_eq!(resized(&mut screen, 4, 4), ["efg", "", "", ""]);
    assert_eq!(resized(&mut screen, 10, 4), ["", "", "", ""]);
    assert_eq!(
        resized(&mut screen, 10, 5),
        ["abcdefg", "", "", "", ""],
        "it was kept"
    );
}

#[test]
fn a_screen_made_smaller_by_its_corner_and_then_as_large_shows_what_it_did() {
    let mut screen = fed(10, 4, b"abcdefghij\r\nklmnopqrst\r\nuvwxyz\r\n$ ");
    assert_eq!(resized(&mut screen, 4, 2), ["yz", "$"]);
    assert_eq!(
        resized(&mut screen, 10, 4),
        ["abcdefghij", "klmnopqrst", "uvwxyz", "$"]
    );
    assert_eq!(resized(&mut screen, 5, 3), ["uvwxy", "z", "$"]);
    assert_eq!(
        resized(&mut screen, 12, 6),
        ["abcdefghij", "klmnopqrst", "uvwxyz", "$", "", ""],
        "larger than it was"
    );
}

#[test]
fn rows_that_output_pushed_off_the_top_come_back_onto_a_taller_screen() {
    let mut screen = fed(10, 3, SIX_LINES);
    assert_eq!(text(&screen), ["4", "5", "6"]);
    assert_eq!(resized(&mut screen, 10, 5), ["2", "3", "4", "5", "6"]);
    assert_eq!(
        resized(&mut screen, 10, 8),
        ["1", "2", "3", "4", "5", "6", "", ""]
    );
}

// Only a region that starts at the screen's first row gives its
// rows to be kept: a row that leaves the top of one that starts
// lower is gone, as it is in every terminal.
#[test]
fn rows_scrolled_out_of_a_region_are_kept_only_where_the_region_starts_at_the_top() {
    let mut from_the_top = fed(10, 4, b"\x1b[1;3r1\r\n2\r\n3\r\n4\r\n5");
    assert_eq!(text(&from_the_top), ["3", "4", "5", ""]);
    assert_eq!(
        resized(&mut from_the_top, 10, 6),
        ["1", "2", "3", "4", "5", ""]
    );
    let mut from_lower = fed(10, 4, b"\x1b[2;4r\x1b[2;1H1\r\n2\r\n3\r\n4\r\n5");
    assert_eq!(text(&from_lower), ["", "3", "4", "5"]);
    assert_eq!(resized(&mut from_lower, 10, 6), ["", "3", "4", "5", "", ""]);
}

// The library keeps whatever it moves up from the screen's first
// row, and asks nothing of why: a row scrolled off by `CSI S`, and
// a line deleted by `CSI M` with the cursor on the first row.
#[test]
fn a_row_scrolled_up_or_deleted_at_the_first_row_is_kept_too() {
    let mut scrolled = fed(10, 3, b"1\r\n2\r\n3\x1b[S");
    assert_eq!(text(&scrolled), ["2", "3", ""]);
    assert_eq!(resized(&mut scrolled, 10, 4), ["1", "2", "3", ""]);
    let mut deleted = fed(10, 3, b"1\r\n2\r\n3\x1b[H\x1b[M");
    assert_eq!(text(&deleted), ["2", "3", ""]);
    assert_eq!(resized(&mut deleted, 10, 4), ["1", "2", "3", ""]);
    let mut deleted_lower = fed(10, 3, b"1\r\n2\r\n3\x1b[2;1H\x1b[M");
    assert_eq!(text(&deleted_lower), ["1", "3", ""]);
    assert_eq!(resized(&mut deleted_lower, 10, 4), ["1", "3", "", ""]);
}

// The library erases the main screen by moving its rows, down to
// the last with anything on it, off the top: they are kept as rows
// that output pushed off are, and a taller screen shows them again.
#[test]
fn the_rows_of_an_erased_screen_come_back_onto_a_taller_screen() {
    let mut screen = fed(10, 4, SIX_LINES);
    assert_eq!(text(&screen), ["3", "4", "5", "6"]);
    feed(&mut screen, b"\x1b[H\x1b[2J$ ");
    assert_eq!(text(&screen), ["$", "", "", ""]);
    assert_eq!(
        resized(&mut screen, 10, 12),
        ["1", "2", "3", "4", "5", "6", "$", "", "", "", "", ""]
    );
}

// What `clear` writes for `xterm-256color` on a Mac: the scrollback
// erased first, and then the screen. So the rows above the screen
// are gone and the screen's own rows are kept.
#[test]
fn what_clear_writes_leaves_the_last_screens_rows_to_come_back() {
    let mut screen = fed(10, 4, SIX_LINES);
    feed(&mut screen, b"\x1b[3J\x1b[H\x1b[2J$ ");
    assert_eq!(text(&screen), ["$", "", "", ""]);
    assert_eq!(
        resized(&mut screen, 10, 12),
        ["3", "4", "5", "6", "$", "", "", "", "", "", "", ""]
    );
}

// The column mode clears the screen too, and is told as the same
// clear, but the library blanks the rows where they are: none of
// them is kept. The row that output pushed off before is.
#[test]
fn the_column_modes_clear_keeps_none_of_the_screens_rows() {
    let mut screen = fed(10, 3, b"1\r\n2\r\n3\r\n4\x1b[?3h");
    assert_eq!(text(&screen), ["", "", ""]);
    assert_eq!(resized(&mut screen, 10, 6), ["1", "", "", "", "", ""]);
}

#[test]
fn an_erase_of_the_scrollback_leaves_nothing_old_for_a_taller_screen() {
    assert_eq!(
        taller_after(b""),
        ["1", "2", "3", "4", "5", "6", "", ""],
        "with no erase the rows come back"
    );
    assert_eq!(
        taller_after(b"\x1b[3J"),
        ["4", "5", "6", "", "", "", "", ""]
    );
}

#[test]
fn a_full_reset_leaves_nothing_old_for_a_taller_screen() {
    assert_eq!(
        taller_after(b""),
        ["1", "2", "3", "4", "5", "6", "", ""],
        "with no reset the rows come back"
    );
    assert_eq!(taller_after(b"\x1bc"), ["", "", "", "", "", "", "", ""]);
    assert_eq!(
        taller_after(b"\x1b[?1049h\x1bc"),
        ["", "", "", "", "", "", "", ""],
        "from the alternate screen too"
    );
}

#[test]
fn the_alternate_screen_keeps_no_row_that_leaves_its_top() {
    let mut by_output = fed(10, 3, b"\x1b[?1049h\x1b[Ha\r\nb\r\nc\r\nd\r\ne");
    assert_eq!(text(&by_output), ["c", "d", "e"]);
    assert_eq!(resized(&mut by_output, 10, 6), ["c", "d", "e", "", "", ""]);
    let mut by_a_shorter_screen = fed(10, 4, b"\x1b[?1049h\x1b[Ha\r\nb\r\nc\r\nd");
    assert_eq!(resized(&mut by_a_shorter_screen, 10, 2), ["c", "d"]);
    assert_eq!(resized(&mut by_a_shorter_screen, 10, 4), ["c", "d", "", ""]);
    let mut by_an_erase = fed(10, 3, b"\x1b[?1049h\x1b[Ha\r\nb\x1b[2J");
    assert_eq!(resized(&mut by_an_erase, 10, 6), [""; 6]);
}

// The main screen is told each new size while it is behind, and
// wrapped again as if it were in front.
#[test]
fn the_main_screen_keeps_its_rows_through_new_sizes_behind_the_alternate_one() {
    let mut screen = fed(10, 4, b"abcdefghij\r\n2\r\n3\r\n4\r\n5\r\n6");
    feed(&mut screen, b"\x1b[?1049h\x1b[Hvim");
    assert_eq!(resized(&mut screen, 4, 2), ["vim", ""]);
    assert_eq!(
        resized(&mut screen, 10, 8),
        ["vim", "", "", "", "", "", "", ""]
    );
    feed(&mut screen, b"\x1b[?1049l");
    assert_eq!(
        text(&screen),
        ["abcdefghij", "2", "3", "4", "5", "6", "", ""]
    );
}

#[test]
fn the_main_screen_made_shorter_behind_the_alternate_one_is_whole_once_taller_in_front() {
    let mut screen = fed(10, 4, SIX_LINES);
    feed(&mut screen, b"\x1b[?1049h\x1b[Hvim");
    let _shorter = resized(&mut screen, 10, 2);
    feed(&mut screen, b"\x1b[?1049l");
    assert_eq!(text(&screen), ["5", "6"]);
    assert_eq!(
        resized(&mut screen, 10, 8),
        ["1", "2", "3", "4", "5", "6", "", ""]
    );
}

// The library erases the scrollback of the screen in front, and
// the alternate screen has none: the main screen's rows are kept.
#[test]
fn an_erase_of_the_scrollback_from_the_alternate_screen_leaves_the_main_screens_rows() {
    assert_eq!(
        taller_after(b"\x1b[?1049h\x1b[3J\x1b[?1049l"),
        ["1", "2", "3", "4", "5", "6", "", ""]
    );
}

// More lines than any bound this screen will have, each its own
// number, on a screen of two rows, which is then made taller than
// all of them: what comes back is the newest, with none left out
// between, and the oldest are gone.
#[test]
fn of_more_rows_than_are_kept_the_oldest_are_gone_and_the_newest_come_back() {
    const LINES: usize = 12_000;
    let mut written = Vec::new();
    for number in 1..=LINES {
        written.extend_from_slice(format!("{number}\r\n").as_bytes());
    }
    let mut screen = fed(10, 2, &written);
    assert_eq!(text(&screen), [LINES.to_string(), String::new()]);
    let shown = resized(&mut screen, 10, 13_000);
    let back: Vec<&String> = shown.iter().take_while(|row| !row.is_empty()).collect();
    assert!(back.len() > 1, "rows above the screen came back");
    assert!(back.len() < LINES, "and not all of them");
    let oldest_back = LINES + 1 - back.len();
    let numbers: Vec<String> = (oldest_back..=LINES)
        .map(|number| number.to_string())
        .collect();
    assert_eq!(back, numbers.iter().collect::<Vec<_>>());
    assert!(
        shown[back.len()..].iter().all(String::is_empty),
        "the rest of the screen is blank"
    );
}

// Rows kept above the screen are never in view by themselves:
// nothing scrolls the screen, and what it shows is its own rows.
#[test]
fn rows_kept_are_not_in_view_until_the_screen_is_larger() {
    let mut screen = fed(10, 3, SIX_LINES);
    assert_eq!(screen.rows().len(), 3);
    feed(&mut screen, b"\r\n7");
    assert_eq!(text(&screen), ["5", "6", "7"]);
    feed(&mut screen, b"\x1b[H\x1b[2J");
    assert_eq!(text(&screen), ["", "", ""]);
    feed(&mut screen, b"\x1b[3J");
    assert_eq!(text(&screen), ["", "", ""]);
}
