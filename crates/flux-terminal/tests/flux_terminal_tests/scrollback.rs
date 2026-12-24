use flux_cells::{Cell, Row};
use flux_terminal::Terminal;
use flux_testlog::logged_by;
use log::Level;

use crate::helpers::{CUT, rows, setup, shown, size, terminal};

// Lines numbered from `from` up to `to`, each ended, as a program
// prints them.
fn numbered(from: usize, to: usize) -> Vec<u8> {
    (from..to)
        .flat_map(|number| format!("{number}\r\n").into_bytes())
        .collect()
}

// Five lines on a screen of three rows: two have left its top.
fn scrolled() -> Terminal {
    let mut terminal = terminal(size(20, 3));
    assert_eq!(terminal.feed(b"1\r\n2\r\n3\r\n4\r\n5"), b"");
    terminal
}

#[test]
fn a_full_screen_is_the_frame_and_nothing_kept_is_above_it() {
    let mut terminal = scrolled();
    assert_eq!(shown(&mut terminal), (rows(["3", "4", "5"]), (1, 2)));
}

#[test]
fn a_taller_pane_shows_the_lines_kept_above_the_screen_and_the_cursor_as_far_down() {
    let mut terminal = scrolled();
    terminal.resize(size(20, 4));
    assert_eq!(shown(&mut terminal), (rows(["2", "3", "4", "5"]), (1, 3)));
    terminal.resize(size(20, 5));
    assert_eq!(
        shown(&mut terminal),
        (rows(["1", "2", "3", "4", "5"]), (1, 4))
    );
}

#[test]
fn a_pane_taller_than_all_there_is_starts_it_at_its_top() {
    let mut terminal = scrolled();
    terminal.resize(size(20, 7));
    assert_eq!(
        shown(&mut terminal),
        (rows(["1", "2", "3", "4", "5", "", ""]), (1, 4))
    );
}

// The taller screen has empty rows at its foot, and they are
// written on before anything leaves its top again.
#[test]
fn what_is_written_after_a_taller_size_goes_on_under_what_was_there() {
    let mut terminal = scrolled();
    terminal.resize(size(20, 4));
    assert_eq!(terminal.feed(b"\r\n6"), b"");
    assert_eq!(shown(&mut terminal), (rows(["3", "4", "5", "6"]), (1, 3)));
    assert_eq!(terminal.feed(b"\r\n7"), b"");
    assert_eq!(shown(&mut terminal), (rows(["4", "5", "6", "7"]), (1, 3)));
    terminal.resize(size(20, 8));
    assert_eq!(
        shown(&mut terminal),
        (rows(["1", "2", "3", "4", "5", "6", "7", ""]), (1, 6))
    );
}

#[test]
fn a_shorter_pane_keeps_what_left_its_top_and_a_taller_one_shows_it_again() {
    let mut terminal = terminal(size(20, 5));
    assert_eq!(terminal.feed(b"1\r\n2\r\n3\r\n4\r\n5"), b"");
    terminal.resize(size(20, 2));
    assert_eq!(shown(&mut terminal), (rows(["4", "5"]), (1, 1)));
    terminal.resize(size(20, 5));
    assert_eq!(
        shown(&mut terminal),
        (rows(["1", "2", "3", "4", "5"]), (1, 4))
    );
}

#[test]
fn a_line_kept_is_wrapped_at_the_panes_width_and_is_as_written_once_it_is_as_wide_again() {
    let mut terminal = terminal(size(20, 3));
    assert_eq!(terminal.feed(b"0123456789abcdefghij\r\nx\r\ny\r\nz"), b"");
    assert_eq!(shown(&mut terminal), (rows(["x", "y", "z"]), (1, 2)));
    terminal.resize(size(8, 6));
    assert_eq!(
        shown(&mut terminal),
        (
            vec![
                Row::from("01234567").wrapping(),
                Row::from("89abcdef").wrapping(),
                Row::from("ghij"),
                Row::from("x"),
                Row::from("y"),
                Row::from("z"),
            ],
            (1, 5)
        )
    );
    terminal.resize(size(20, 6));
    assert_eq!(
        shown(&mut terminal),
        (
            rows(["0123456789abcdefghij", "x", "y", "z", "", ""]),
            (1, 3)
        )
    );
}

// A line still being written when its first rows leave the screen
// waits above it, and is drawn with the lines kept.
#[test]
fn the_start_of_the_line_the_screen_goes_on_from_is_drawn_above_it() {
    let mut terminal = terminal(size(5, 3));
    assert_eq!(terminal.feed(b"first\r\nabcdefghijklmnopq"), b"");
    assert_eq!(
        shown(&mut terminal).0,
        [
            Row::from("fghij").wrapping(),
            Row::from("klmno").wrapping(),
            Row::from("pq")
        ]
    );
    // The cursor two rows up, and all under it erased: the screen
    // has two rows of room.
    assert_eq!(terminal.feed(b"\x1b[2A\x1b[J"), b"");
    assert_eq!(
        shown(&mut terminal),
        (
            vec![
                Row::from("first"),
                Row::from("abcde").wrapping(),
                Row::from("fg")
            ],
            (2, 2)
        )
    );
}

// The rows a program erased are kept, and are not shown: a pane is
// not to fill again with what its program cleared away.
#[test]
fn nothing_from_before_an_erase_of_the_screen_is_shown_however_tall_the_pane() {
    let mut terminal = scrolled();
    assert_eq!(terminal.feed(b"\x1b[H\x1b[2J$ "), b"");
    assert_eq!(shown(&mut terminal), (rows(["$", "", ""]), (2, 0)));
    terminal.resize(size(20, 9));
    assert_eq!(
        shown(&mut terminal),
        (rows(["$", "", "", "", "", "", "", "", ""]), (2, 0))
    );
}

#[test]
fn what_leaves_the_screen_after_an_erase_is_shown_above_it() {
    let mut terminal = scrolled();
    assert_eq!(terminal.feed(b"\x1b[H\x1b[2Ja\r\nb\r\nc\r\nd"), b"");
    assert_eq!(shown(&mut terminal), (rows(["b", "c", "d"]), (1, 2)));
    terminal.resize(size(20, 9));
    assert_eq!(
        shown(&mut terminal),
        (rows(["a", "b", "c", "d", "", "", "", "", ""]), (1, 3))
    );
}

#[test]
fn an_erase_of_the_scrollback_empties_the_lines_kept() {
    let mut terminal = scrolled();
    assert_eq!(terminal.feed(b"\x1b[3J"), b"");
    terminal.resize(size(20, 6));
    assert_eq!(
        shown(&mut terminal),
        (rows(["3", "4", "5", "", "", ""]), (1, 2))
    );
}

// What `clear` writes on a Mac: the scrollback, home, the screen.
// The screen's own rows are kept by its erase, and are under the
// floor.
#[test]
fn after_what_clear_writes_a_taller_pane_shows_nothing_old() {
    let mut terminal = scrolled();
    assert_eq!(terminal.feed(b"\x1b[3J\x1b[H\x1b[2J$ "), b"");
    terminal.resize(size(20, 6));
    assert_eq!(
        shown(&mut terminal),
        (rows(["$", "", "", "", "", ""]), (2, 0))
    );
}

#[test]
fn a_full_reset_empties_the_lines_kept() {
    let mut terminal = scrolled();
    assert_eq!(terminal.feed(b"\x1bc"), b"");
    terminal.resize(size(20, 6));
    assert_eq!(
        shown(&mut terminal),
        (rows(["", "", "", "", "", ""]), (0, 0))
    );
}

// The column mode blanks the screen's rows where they are, and
// homes the cursor: none left the screen. The pane is still not to
// show, above a screen its program has just cleared, what was there
// before, so the floor is put at this clear as at an erase. What
// is written after it is shown as any line is.
#[test]
fn nothing_from_before_the_column_modes_clear_is_shown_however_tall_the_pane() {
    let mut terminal = scrolled();
    assert_eq!(terminal.feed(b"\x1b[?3h"), b"");
    assert_eq!(shown(&mut terminal), (rows(["", "", ""]), (0, 0)));
    terminal.resize(size(20, 6));
    assert_eq!(
        shown(&mut terminal),
        (rows(["", "", "", "", "", ""]), (0, 0))
    );
    assert_eq!(terminal.feed(b"a\r\nb\r\nc\r\nd\r\ne\r\nf\r\ng"), b"");
    assert_eq!(
        shown(&mut terminal),
        (rows(["b", "c", "d", "e", "f", "g"]), (1, 5))
    );
    terminal.resize(size(20, 9));
    assert_eq!(
        shown(&mut terminal),
        (rows(["a", "b", "c", "d", "e", "f", "g", "", ""]), (1, 6))
    );
}

// One thing the floor does not hide, and it is let stand: the rows
// that wait above the screen are no line kept, so the start of a
// line that went on onto the screen when the column mode cleared it
// is still drawn above, where there is room. An erase of the screen
// has no such rows, as it moves the line's rest up to them.
#[test]
fn the_start_of_a_line_the_column_mode_cleared_the_rest_of_is_still_drawn_above() {
    let mut cleared = terminal(size(5, 2));
    assert_eq!(cleared.feed(b"abcdefghijklm\x1b[?3h"), b"");
    assert_eq!(
        shown(&mut cleared),
        (vec![Row::from("abcde").wrapping(), Row::default()], (0, 1))
    );

    let mut erased = terminal(size(5, 2));
    assert_eq!(erased.feed(b"abcdefghijklm\x1b[H\x1b[2J"), b"");
    assert_eq!(shown(&mut erased), (rows(["", ""]), (0, 0)));
}

#[test]
fn the_alternate_screen_is_shown_alone_and_what_was_kept_is_back_after_it() {
    let mut terminal = scrolled();
    terminal.resize(size(20, 6));
    let before = shown(&mut terminal);
    assert_eq!(before, (rows(["1", "2", "3", "4", "5", ""]), (1, 4)));
    assert_eq!(terminal.feed(b"\x1b[?1049h\x1b[Halt"), b"");
    assert_eq!(
        shown(&mut terminal),
        (rows(["alt", "", "", "", "", ""]), (3, 0))
    );
    assert_eq!(terminal.feed(b"\x1b[?1049l"), b"");
    assert_eq!(shown(&mut terminal), before);
}

#[test]
fn a_clear_on_the_alternate_screen_changes_nothing_kept() {
    let mut terminal = scrolled();
    assert_eq!(terminal.feed(b"\x1b[?1049h\x1b[2J\x1b[3J\x1b[?1049l"), b"");
    terminal.resize(size(20, 6));
    assert_eq!(
        shown(&mut terminal),
        (rows(["1", "2", "3", "4", "5", ""]), (1, 4))
    );
}

#[test]
fn nothing_scrolls_off_the_alternate_screen_into_the_lines_kept() {
    let mut terminal = scrolled();
    assert_eq!(terminal.feed(b"\x1b[?1049h"), b"");
    assert_eq!(terminal.feed(&numbered(100, 200)), b"");
    assert_eq!(terminal.feed(b"\x1b[?1049l"), b"");
    terminal.resize(size(20, 9));
    assert_eq!(
        shown(&mut terminal),
        (rows(["1", "2", "3", "4", "5", "", "", "", ""]), (1, 4))
    );
}

// 64 KiB in one feed, as a shell's reader hands it on: thousands of
// rows more than the screen keeps above it, so the screen stops the
// feed for a lift again and again.
const FLOOD_BYTES: usize = 64 * 1024;

fn flood() -> (Vec<u8>, Vec<String>) {
    let mut bytes = Vec::new();
    let mut lines = Vec::new();
    while bytes.len() < FLOOD_BYTES {
        let line = format!("line {}", lines.len());
        bytes.extend_from_slice(line.as_bytes());
        bytes.extend_from_slice(b"\r\n");
        lines.push(line);
    }
    (bytes, lines)
}

// Feeds a terminal, and gives what Flux's own crates logged of it:
// the terminal's library logs each thing it is fed, at trace.
fn fed_and_said(terminal: &mut Terminal, bytes: &[u8]) -> Vec<(Level, String)> {
    let (answered, lines) = logged_by(|| terminal.feed(bytes));
    assert_eq!(answered, b"");
    lines
        .into_iter()
        .filter(|line| line.target.starts_with("flux_"))
        .map(|line| (line.level, line.text))
        .collect()
}

fn texts(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .map(|row| row.cells().iter().map(|cell| cell.character()).collect())
        .collect()
}

#[test]
fn a_flood_in_one_feed_loses_no_line_while_the_budget_holds_them() {
    let (bytes, lines) = flood();
    assert!(
        lines.len() > 5_000,
        "more rows than the screen keeps: {}",
        lines.len()
    );
    let mut terminal = terminal(size(20, 3));
    assert_eq!(
        fed_and_said(&mut terminal, &bytes),
        [],
        "nothing went unlifted, and the budget is not full"
    );
    let tall = u16::try_from(lines.len() + 1).expect("under 65,536 lines");
    terminal.resize(size(20, tall));
    let (drawn, cursor) = shown(&mut terminal);
    let mut all = lines;
    all.push(String::new());
    assert_eq!(texts(&drawn), all);
    assert_eq!(cursor, (0, tall - 1));
}

#[test]
fn a_flood_past_the_budget_keeps_exactly_the_budgets_last_lines() {
    const BUDGET: usize = 100;
    let (bytes, lines) = flood();
    let mut terminal = Terminal::new(size(20, 3), setup().with_scrollback_lines(BUDGET));
    assert_eq!(
        fed_and_said(&mut terminal, &bytes),
        [(
            Level::Debug,
            "the scrollback holds its 100 lines: from here on the oldest go as new ones come"
                .to_owned()
        )],
        "and nothing went unlifted"
    );
    terminal.resize(size(20, 300));
    let (drawn, cursor) = shown(&mut terminal);
    // The screen's own rows: the last two lines, and the cursor's.
    let on_screen = 2;
    let mut kept: Vec<String> = lines[lines.len() - on_screen - BUDGET..].to_vec();
    kept.resize(300, String::new());
    assert_eq!(texts(&drawn), kept);
    assert_eq!(
        cursor,
        (0, u16::try_from(BUDGET + on_screen).expect("small"))
    );
}

#[test]
fn a_budget_of_no_lines_keeps_nothing_above_the_screen() {
    let mut terminal = Terminal::new(size(20, 3), setup().with_scrollback_lines(0));
    assert_eq!(terminal.feed(b"1\r\n2\r\n3\r\n4\r\n5"), b"");
    terminal.resize(size(20, 6));
    assert_eq!(
        shown(&mut terminal),
        (rows(["3", "4", "5", "", "", ""]), (1, 2))
    );
}

// None keeps nothing: not a line, and not the part of a line that
// the screen gives up while the line is still being written (a
// line of a thousand rows or more above the screen). What comes of
// that line later is joined onto nothing, and is not kept either.
#[test]
fn a_budget_of_no_lines_keeps_no_part_of_a_line_still_being_written() {
    let line: String = "0123456789".chars().cycle().take(10_060).collect();
    let mut terminal = Terminal::new(size(10, 4), setup().with_scrollback_lines(0));
    assert_eq!(terminal.feed(line.as_bytes()), b"");
    terminal.resize(size(10, 40));
    let (drawn, cursor) = shown(&mut terminal);
    let mut rest = vec![Row::from("0123456789").wrapping(); 5];
    rest.push(Row::from("0123456789"));
    rest.resize(40, Row::default());
    assert_eq!(
        (drawn, cursor),
        (rest, (9, 5)),
        "the six rows the screen still had, and nothing above them"
    );

    let pushed_off = ["\r\n", &"x\r\n".repeat(45)].concat();
    assert_eq!(terminal.feed(pushed_off.as_bytes()), b"");
    terminal.resize(size(10, 80));
    let (after, _) = shown(&mut terminal);
    let mut on_screen = vec![Row::from("x"); 39];
    on_screen.resize(80, Row::default());
    assert_eq!(after, on_screen);
}

// `CSI X` erases the second cell of the first wide character, and
// `CSI @` pushes that of the other past the screen's edge.
#[test]
fn a_cut_wide_character_that_left_the_screen_is_drawn_as_it_was_and_so_is_all_after_it() {
    let written = "a\u{6f22}\x1b[D\x1b[X\x1b[Cbc\u{6f22}\x1b[4G\x1b[@\r\nx\r\ny".as_bytes();
    let was = Row::new(vec![
        Cell::new('a'),
        CUT,
        Cell::BLANK,
        Cell::BLANK,
        Cell::new('b'),
        Cell::new('c'),
        CUT,
    ]);
    let mut on_screen = terminal(size(7, 3));
    assert_eq!(on_screen.feed(written), b"");
    assert_eq!(shown(&mut on_screen).0[0], was);

    let mut kept = terminal(size(7, 2));
    assert_eq!(kept.feed(written), b"");
    assert_eq!(shown(&mut kept).0, rows(["x", "y"]));
    kept.resize(size(7, 3));
    let (drawn, cursor) = shown(&mut kept);
    assert_eq!(drawn, [was, Row::from("x"), Row::from("y")]);
    assert_eq!(cursor, (1, 2));
}
