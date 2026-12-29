use flux_screenbuffer::{Batch, Cleared, Happened, NotWhole, Screen, Title};

use crate::helpers::{Told, osc, osc_st, replied, screen, set, text, told};

#[test]
fn an_osc_is_told_with_the_screen_holding_what_came_before_it_and_nothing_after() {
    let mut screen = screen(20, 3);
    let all = told(&mut screen, b"before\x1b]133;A\x07after");
    assert_eq!(
        all,
        [Told {
            happened: osc(b"133;A"),
            rows: vec!["before".to_owned(), String::new(), String::new()],
            in_front: Screen::Main,
        }]
    );
    assert_eq!(text(&screen)[0], "beforeafter", "the rest is fed after");
}

#[test]
fn two_things_are_each_told_with_the_screen_at_their_own_byte() {
    let mut screen = screen(20, 2);
    let all = told(&mut screen, b"a\x1b]1\x07b\x1b]2\x07c");
    let rows: Vec<&str> = all.iter().map(|told| told.rows[0].as_str()).collect();
    assert_eq!(rows, ["a", "ab"]);
    assert_eq!(all[0].happened, osc(b"1"));
    assert_eq!(all[1].happened, osc(b"2"));
    assert_eq!(text(&screen)[0], "abc");
}

// The bell that ends an OSC is that OSC's end and rings nothing.
#[test]
fn the_bells_rung_are_counted_however_the_bytes_are_split_and_an_osc_s_end_is_none() {
    let bytes = b"a\x07b\x1b]1\x07c\x07\x07";
    for at in 0..=bytes.len() {
        let mut screen = screen(20, 2);
        assert_eq!(screen.rang(), 0);
        let parts: [&[u8]; 2] = bytes.split_at(at).into();
        for part in parts {
            let _told = told(&mut screen, part);
        }
        assert_eq!(screen.rang(), 3, "split at {at}");
        assert_eq!(text(&screen)[0], "abc", "and a bell writes nothing");
        let _reset = told(&mut screen, b"\x1bc\x07");
        assert_eq!(screen.rang(), 4, "a reset leaves the count");
    }
}

// Text of one, two and three bytes a character, a wide character and
// a mark that combines; an OSC ended each way, one cut short by a
// cancel, one of 15 parts and one of 16; a clear of each kind, the
// column mode among them; both screens; a batch; two modes in one
// sequence, three times; a question about the cursor and one about
// a mode; a title kept, another set and the first put back; and a reset.
const EVERYTHING: &[u8] = "ab\r\n\u{e9}\u{6f22}e\u{301}\x1b]133;A\x07c\x1b]7;file://h/p\x1b\\d\
    \x1b[2J\x1b[He\x1b[?1049halt\x1b[6n\x1b[?25$p\x1b[?2026hf\x1b[?2026l\x1b[?1049lg\
    \x1b[3J\x1b[2;3Hh\x1b[?3;1049hi\x1b[?1049lj\x1b[?2026;1049hk\x1b[?2026;1049ll\
    \x1b[?3lm\x1b]2;cut\x18n\x1b]1;2;3;4;5;6;7;8;9;10;11;12;13;14;15\x07o\
    \x1b]1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16\x07p\
    \x1b[22t\x1b]0;h\u{e9}\x07q\x1b[23t\x1bcend"
    .as_bytes();

// What every byte fed in these parts, one after another, told, and
// the screen they leave.
fn in_parts(parts: &[&[u8]]) -> (Vec<Told>, Vec<String>) {
    let mut screen = screen(12, 4);
    let mut all = Vec::new();
    for part in parts {
        all.extend(told(&mut screen, part));
    }
    (all, text(&screen))
}

#[test]
fn the_bytes_that_are_split_tell_things_of_every_kind() {
    let (whole, last) = in_parts(&[EVERYTHING]);
    let things: Vec<Happened> = whole.into_iter().map(|told| told.happened).collect();
    assert_eq!(
        things,
        [
            osc(b"133;A"),
            osc_st(b"7;file://h/p"),
            Happened::Cleared(Cleared::Screen),
            // The rows the clear moved off the screen are about to be
            // behind the other one.
            Happened::RowsGoNext,
            Happened::Switched(Screen::Alternate),
            replied(b"\x1b[1;5R"),
            replied(b"\x1b[?25;1$y"),
            Happened::Batch(Batch::Began),
            Happened::Batch(Batch::Ended),
            Happened::Switched(Screen::Main),
            // Nobody lifted them, and they are about to be erased.
            Happened::RowsGoNext,
            Happened::Cleared(Cleared::Scrollback),
            Happened::Cleared(Cleared::Screen),
            Happened::Switched(Screen::Alternate),
            Happened::Switched(Screen::Main),
            Happened::Batch(Batch::Began),
            Happened::Switched(Screen::Alternate),
            Happened::Batch(Batch::Ended),
            Happened::Switched(Screen::Main),
            Happened::Cleared(Cleared::Screen),
            osc_st(b"2;cut"),
            set("cut"),
            osc(b"1;2;3;4;5;6;7;8;9;10;11;12;13;14;15"),
            Happened::OscNotWhole(NotWhole::TooManyParts),
            osc("0;h\u{e9}".as_bytes()),
            set("h\u{e9}"),
            Happened::Titled(Title::PutBack(Some("cut".to_owned()))),
            Happened::Reset,
        ]
    );
    assert_eq!(last[0], "end");
}

#[test]
fn bytes_split_in_two_anywhere_tell_the_same_things_with_the_same_screens() {
    let whole = in_parts(&[EVERYTHING]);
    for at in 0..=EVERYTHING.len() {
        let parts = [&EVERYTHING[..at], &EVERYTHING[at..]];
        assert_eq!(in_parts(&parts), whole, "split at {at}");
    }
}

#[test]
fn bytes_split_in_three_anywhere_tell_the_same_things_with_the_same_screens() {
    let whole = in_parts(&[EVERYTHING]);
    for first_cut in 0..=EVERYTHING.len() {
        for second_cut in first_cut..=EVERYTHING.len() {
            let parts = [
                &EVERYTHING[..first_cut],
                &EVERYTHING[first_cut..second_cut],
                &EVERYTHING[second_cut..],
            ];
            assert_eq!(
                in_parts(&parts),
                whole,
                "split at {first_cut} and {second_cut}"
            );
        }
    }
}

#[test]
fn bytes_fed_one_at_a_time_tell_the_same_things_with_the_same_screens() {
    let bytes: Vec<&[u8]> = EVERYTHING.chunks(1).collect();
    assert_eq!(in_parts(&bytes), in_parts(&[EVERYTHING]));
}

#[test]
fn an_osc_whose_end_comes_in_a_later_feed_is_told_then_and_not_before() {
    let mut screen = screen(20, 2);
    assert_eq!(told(&mut screen, b"a\x1b]133;C"), []);
    assert_eq!(text(&screen)[0], "a");
    let all = told(&mut screen, b"\x07b");
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].happened, osc(b"133;C"));
    assert_eq!(all[0].rows[0], "a");
    assert_eq!(text(&screen)[0], "ab");
}

// A build that told of everything but an OSC would pass a test of
// the other things alone.
#[test]
fn an_osc_between_two_other_things_is_told_between_them_with_the_screen_at_it() {
    let mut screen = screen(30, 2);
    let all = told(&mut screen, b"one\x1b[2Jtwo\x1b]133;A\x07three\x1b[6nfour");
    let at = |row: &str| vec![row.to_owned(), String::new()];
    assert_eq!(
        all,
        [
            Told {
                happened: Happened::Cleared(Cleared::Screen),
                rows: at(""),
                in_front: Screen::Main,
            },
            Told {
                happened: osc(b"133;A"),
                rows: at("   two"),
                in_front: Screen::Main,
            },
            Told {
                happened: replied(b"\x1b[1;12R"),
                rows: at("   twothree"),
                in_front: Screen::Main,
            },
        ]
    );
    assert_eq!(text(&screen)[0], "   twothreefour");
}
