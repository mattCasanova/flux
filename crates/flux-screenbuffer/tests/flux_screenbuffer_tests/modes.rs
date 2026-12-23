use flux_screenbuffer::{Happened, Modes};

use crate::helpers::{happened, replied, screen, text, told};

const ASKED: Modes = Modes { app_cursor: true };
const NOT_ASKED: Modes = Modes { app_cursor: false };

#[test]
fn a_new_screen_has_been_asked_nothing() {
    assert_eq!(screen(20, 4).modes(), NOT_ASKED);
    assert_eq!(Modes::default(), NOT_ASKED);
}

#[test]
fn the_cursor_key_mode_is_asked_for_when_set_and_not_once_reset() {
    let mut screen = screen(20, 4);
    assert_eq!(happened(&mut screen, b"a\x1b[?1hb"), []);
    assert_eq!(screen.modes(), ASKED);
    assert_eq!(happened(&mut screen, b"c\x1b[?1ld"), []);
    assert_eq!(screen.modes(), NOT_ASKED);
    assert_eq!(text(&screen)[0], "abcd");
}

// Mode 1 with no `?` is another mode, and so is every other private
// one: the alternate screen's among them, which vim sets beside it.
#[test]
fn no_other_mode_asks_for_the_cursor_keys() {
    for other in [
        &b"\x1b[1h"[..],
        b"\x1b[?7h",
        b"\x1b[?25l",
        b"\x1b[?1049h",
        b"\x1b[?2004h",
        b"\x1b=",
    ] {
        let mut screen = screen(20, 4);
        let _told = happened(&mut screen, other);
        assert_eq!(screen.modes(), NOT_ASKED, "{other:?}");
    }
}

#[test]
fn the_mode_asked_for_on_one_screen_holds_on_the_other() {
    let mut screen = screen(20, 4);
    let _switched = happened(&mut screen, b"\x1b[?1049h\x1b[?1h");
    assert_eq!(screen.modes(), ASKED);
    let _back = happened(&mut screen, b"\x1b[?1049l");
    assert_eq!(screen.modes(), ASKED, "until the program resets it");
}

#[test]
fn a_full_reset_takes_back_what_was_asked() {
    let mut screen = screen(20, 4);
    let _set = happened(&mut screen, b"\x1b[?1h");
    assert_eq!(happened(&mut screen, b"\x1bc"), [Happened::Reset]);
    assert_eq!(screen.modes(), NOT_ASKED);
}

#[test]
fn the_mode_is_read_at_its_own_byte_while_the_feed_steps() {
    let mut screen = screen(20, 4);
    let bytes = b"\x1b[6n\x1b[?1h\x1b[6n\x1b[?1l\x1b[6n";
    let mut asked = Vec::new();
    let mut feed = screen.feed(bytes);
    while let Some(happened) = feed.step() {
        assert_eq!(happened, replied(b"\x1b[1;1R"));
        asked.push(feed.screen().modes());
    }
    assert_eq!(asked, [NOT_ASKED, ASKED, NOT_ASKED]);
}

#[test]
fn the_mode_set_in_bytes_split_anywhere_is_the_mode_set_in_bytes_fed_whole() {
    let bytes = b"\x1b[?1h";
    for cut in 1..bytes.len() {
        let mut screen = screen(20, 4);
        let (first, second) = bytes.split_at(cut);
        let _first = happened(&mut screen, first);
        assert_eq!(screen.modes(), NOT_ASKED, "cut at {cut}");
        let _second = happened(&mut screen, second);
        assert_eq!(screen.modes(), ASKED, "cut at {cut}");
    }
}

// The Kitty keyboard protocol is not spoken yet. A program finds
// out by asking (`CSI ? u`) and then asking what the terminal is:
// with an answer to the second alone, it knows there is none. So no
// set of flags a program pushes may be kept, and its question gets
// no answer, or a program would send keys a way they are not read.
// (Kept flags would also be counted by the library, which panics at
// the 4,096th.)
#[test]
fn a_program_that_asks_for_the_kitty_keyboard_protocol_is_not_answered() {
    let mut screen = screen(20, 4);
    let all = told(
        &mut screen,
        b"\x1b[>1u\x1b[?u\x1b[c\x1b[=5;1u\x1b[?u\x1b[<u",
    );
    let happened: Vec<Happened> = all.into_iter().map(|told| told.happened).collect();
    assert_eq!(happened, [replied(b"\x1b[?6c")]);
    assert_eq!(screen.modes(), NOT_ASKED);
}

#[test]
fn more_sets_of_keyboard_flags_than_the_library_can_keep_are_pushed_and_nothing_breaks() {
    let mut screen = screen(20, 4);
    let pushes = b"\x1b[>1u".repeat(5_000);
    assert_eq!(happened(&mut screen, &pushes), []);
    assert_eq!(happened(&mut screen, b"\x1b[?u"), []);
}
