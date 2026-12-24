// A pane that is no whole number of rows tall: its shell has the whole
// ones, and what it shows is laid out by all of it.

use flux_math::RowsUp;
use flux_terminal::Terminal;

use crate::helpers::{setup, size};
use crate::marks::nonce;
use crate::strips::{PANE, feed, frame, heights, prompt, ran, shown, start};

const OVER: f32 = 0.4;
const STRIP: f32 = 1.5;
const CLEAR: &str = "\x1b[H\x1b[2J";
const FIVE: &str = "a\r\nb\r\nc\r\nd\r\ne";

fn marked(lines: usize) -> Terminal {
    let setup = setup().with_nonce(nonce()).with_scrollback_lines(lines);
    Terminal::in_pane(PANE, heights(OVER, STRIP), setup)
}

fn plain() -> Terminal {
    Terminal::in_pane(PANE, heights(OVER, STRIP), setup())
}

fn after(bytes: &str) -> Terminal {
    let mut terminal = marked(100);
    feed(&mut terminal, bytes);
    terminal
}

fn shows<const N: usize>(terminal: &mut Terminal, expected: [(&str, f32); N], said: &str) {
    let shown = shown(&frame(terminal));
    let names: Vec<&str> = shown.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, expected.map(|(name, _)| name), "{said}: {shown:?}");
    for ((name, down), (_, its)) in shown.iter().zip(expected) {
        assert!((down - its).abs() < 0.002, "{said}: {name} at {down}");
    }
}

fn scrolled(terminal: &mut Terminal, up: f32) {
    terminal.scroll(RowsUp::new(up));
}

const AT_REST: [(&str, f32); 5] = [("7", -0.1), ("8", 0.9), ("9", 1.9), ("-", 2.9), (">", 4.4)];

#[test]
fn at_rest_the_newest_row_is_at_the_rooms_foot_and_what_is_above_is_cut_at_its_top() {
    let mut terminal = after(&[ran(9), prompt()].concat());
    shows(&mut terminal, AT_REST, "at rest");
    assert_eq!(terminal.size(), PANE, "its program has the whole rows");
    let mut plain = plain();
    feed(&mut plain, "1\r\n2\r\n3\r\n4\r\n5\r\n6");
    let rest = [
        ("1", -0.6),
        ("2", 0.4),
        ("3", 1.4),
        ("4", 2.4),
        ("5", 3.4),
        ("6", 4.4),
    ];
    shows(&mut plain, rest, "with no marks");
}

#[test]
fn what_fits_the_room_is_at_its_top_and_a_part_of_a_row_too_many_moves_it_by_that_part() {
    let running = [&prompt(), "cmd\r\n", &start(), "1\r\n2"].concat();
    let mut terminal = after(&running);
    let all = [("-", 0.0), ("> cmd", 1.5), ("1", 2.5), ("2", 3.5)];
    shows(&mut terminal, all, "it fits");
    feed(&mut terminal, "\r\n3");
    let moved = [
        ("-", -0.1),
        ("> cmd", 1.4),
        ("1", 2.4),
        ("2", 3.4),
        ("3", 4.4),
    ];
    shows(&mut terminal, moved, "a tenth too many");
    let mut plain = plain();
    feed(&mut plain, FIVE);
    let whole = [("a", 0.0), ("b", 1.0), ("c", 2.0), ("d", 3.0), ("e", 4.0)];
    shows(&mut plain, whole, "the screen's own rows");
}

// `top` and `watch` draw on the main screen, and clear it first. One
// that does not has every row of its own in view all the same.
#[test]
fn a_cleared_screen_is_at_the_rooms_top_and_so_is_a_program_that_fills_it() {
    let of_a_command = [ran(9), prompt(), "top\r\n".into(), start()].concat();
    let lines = "1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n";
    let full = [("a", 0.0), ("b", 1.0), ("c", 2.0), ("d", 3.0), ("e", 4.0)];
    for (mut terminal, before, above) in [
        (marked(100), of_a_command.as_str(), "> top"),
        (plain(), lines, "3"),
    ] {
        feed(&mut terminal, before);
        feed(&mut terminal, CLEAR);
        shows(&mut terminal, [], "cleared");
        feed(&mut terminal, FIVE);
        shows(&mut terminal, full, "full");
        feed(&mut terminal, &[CLEAR, "a"].concat());
        shows(&mut terminal, [("a", 0.0)], "again");

        let mut never_cleared = if above == "3" { plain() } else { marked(100) };
        feed(&mut never_cleared, before);
        feed(&mut never_cleared, &["\x1b[H", FIVE].concat());
        let under = [
            (above, -0.6),
            ("a", 0.4),
            ("b", 1.4),
            ("c", 2.4),
            ("d", 3.4),
            ("e", 4.4),
        ];
        shows(&mut never_cleared, under, "not cleared");
    }
    let mut erased = after(&[ran(9), prompt()].concat());
    feed(&mut erased, "\x1b[3J");
    shows(&mut erased, AT_REST, "an erase of the scrollback alone");
}

#[test]
fn a_view_scrolled_goes_from_the_oldest_row_to_that_same_rest_and_follows_from_there() {
    let mut terminal = after(&[ran(9), prompt()].concat());
    shows(&mut terminal, AT_REST, "at rest");
    scrolled(&mut terminal, 100.0);
    let top = [
        ("-", 0.0),
        ("> cmd", 1.5),
        ("1", 2.5),
        ("2", 3.5),
        ("3", 4.5),
    ];
    shows(&mut terminal, top, "the oldest");
    scrolled(&mut terminal, 1.0);
    assert_eq!(terminal.latest().frame, None, "there is no further up");
    scrolled(&mut terminal, -100.0);
    shows(&mut terminal, AT_REST, "and back");
    scrolled(&mut terminal, -1.0);
    assert_eq!(terminal.latest().frame, None, "nor down");
    // A part of a row above the rest is a view scrolled.
    scrolled(&mut terminal, 0.2);
    let _above = frame(&mut terminal);
    feed(&mut terminal, "x\r\ny");
    let first = shown(&frame(&mut terminal))[0].clone();
    assert_eq!(first.0, "6");
    assert!((first.1 + 0.9).abs() < 0.002, "it stays: {first:?}");
    scrolled(&mut terminal, -100.0);
    let _rest = frame(&mut terminal);
    feed(&mut terminal, "\r\nz");
    let last = shown(&frame(&mut terminal)).pop();
    assert_eq!(last.map(|(name, _)| name).as_deref(), Some("z"));
}

// As a window's edge is dragged: the first four are the same rows.
#[test]
fn a_room_that_grows_by_parts_of_a_row_moves_a_view_at_rest_and_not_one_scrolled() {
    let mut rests = after(&[ran(9), prompt()].concat());
    let mut stays = after(&[ran(9), prompt()].concat());
    let _first = (frame(&mut rests), frame(&mut stays));
    scrolled(&mut stays, 3.0);
    let top = shown(&frame(&mut stays))[..2].to_vec();
    for (rows, over) in [(5, 0.0), (5, 0.3), (5, 0.7), (5, 0.95), (6, 0.0), (6, 0.4)] {
        let room = f32::from(rows) + over;
        for terminal in [&mut rests, &mut stays] {
            terminal.resize_in_pane(size(10, rows), heights(over, STRIP));
            assert_eq!(terminal.size().rows, rows);
        }
        let rest = frame(&mut rests);
        let (last, down) = shown(&rest).pop().expect("a prompt");
        assert_eq!(last, ">", "in {room}");
        assert!((down - (room - 1.0)).abs() < 0.002, "{down} in {room}");
        assert!(rest.cursor().is_some());
        assert_eq!(shown(&frame(&mut stays))[..2], top, "in {room}");
        rests.resize_in_pane(size(10, rows), heights(over, STRIP));
        assert_eq!(rests.latest().frame, None, "{room} is told again");
    }
}

#[test]
fn a_pane_with_no_marks_dragged_by_parts_of_a_row_is_drawn_at_each_on_the_rooms_foot() {
    let mut plain = plain();
    feed(&mut plain, "1\r\n2\r\n3\r\n4\r\n5\r\n6");
    let _first = frame(&mut plain);
    for over in [0.5, 0.9, 0.2, 0.0, 0.1] {
        plain.resize_in_pane(PANE, heights(over, STRIP));
        assert_eq!(plain.size(), PANE);
        let dragged = frame(&mut plain);
        let (last, down) = shown(&dragged).pop().expect("a row");
        assert_eq!(last, "6", "{over} over");
        assert!((down - (4.0 + over)).abs() < 0.002, "{down} with {over}");
        assert_eq!(dragged.strips(), []);
        plain.resize_in_pane(PANE, heights(over, STRIP));
        assert_eq!(plain.latest().frame, None, "{over} is told again");
    }
}

#[test]
fn the_alternate_screen_is_at_the_rooms_top_whatever_its_height() {
    let mut terminal = after(&[ran(9), prompt()].concat());
    feed(&mut terminal, &["\x1b[?1049h\x1b[H", FIVE].concat());
    let full = [("a", 0.0), ("b", 1.0), ("c", 2.0), ("d", 3.0), ("e", 4.0)];
    shows(&mut terminal, full, "vim");
    terminal.resize_in_pane(PANE, heights(0.9, STRIP));
    assert_eq!(terminal.latest().frame, None, "nothing it shows is another");
    feed(&mut terminal, "\x1b[?1049l");
    let half_more = [
        ("6", -0.6),
        ("7", 0.4),
        ("8", 1.4),
        ("9", 2.4),
        ("-", 3.4),
        (">", 4.9),
    ];
    shows(&mut terminal, half_more, "the main one is in the new room");
}

// Nothing is there to draw over the program's own rows.
#[test]
fn a_full_pane_with_no_marks_and_no_line_kept_has_the_part_over_blank_at_its_foot() {
    let setup = setup().with_scrollback_lines(0);
    let mut terminal = Terminal::in_pane(PANE, heights(OVER, STRIP), setup);
    feed(&mut terminal, &["1\r\n2\r\n", FIVE].concat());
    let full = [("a", 0.0), ("b", 1.0), ("c", 2.0), ("d", 3.0), ("e", 4.0)];
    shows(&mut terminal, full, "full");
}

// Its command's rows are lines kept already, as many as its screen has.
#[test]
fn a_pane_with_marks_asked_to_keep_no_line_shows_its_last_commands_rows() {
    let mut terminal = marked(0);
    feed(&mut terminal, &ran(9));
    // Under them is the cursor's row.
    let ended = [("5", -0.6), ("6", 0.4), ("7", 1.4), ("8", 2.4), ("9", 3.4)];
    shows(&mut terminal, ended, "at its end");
}
