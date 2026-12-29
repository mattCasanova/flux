use flux_math::GridSize;
use flux_screenbuffer::{Batch, Cleared, Happened, Screen};

use crate::helpers::{Told, as_rows, happened, osc, screen, text, told};

const BLANK: [&str; 3] = ["", "", ""];

#[test]
fn an_erase_of_the_whole_screen_is_a_clear_told_once_with_the_screen_empty() {
    let mut screen = screen(10, 3);
    let all = told(&mut screen, b"one\r\ntwo\x1b[2Jthree");
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].happened, Happened::Cleared(Cleared::Screen));
    assert_eq!(
        all[0].rows, BLANK,
        "the rows are gone and `three` is not there"
    );
    assert_eq!(text(&screen), ["", "   three", ""], "the cursor stays put");
}

#[test]
fn an_erase_of_what_scrolled_off_is_a_clear_of_the_scrollback_and_leaves_the_screen() {
    let mut screen = screen(10, 3);
    let all = told(&mut screen, b"one\x1b[3Jtwo");
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].happened, Happened::Cleared(Cleared::Scrollback));
    assert_eq!(all[0].rows, ["one", "", ""]);
}

#[test]
fn an_erase_of_part_of_the_screen_is_no_clear() {
    let mut screen = screen(10, 3);
    for part in [
        &b"\x1b[J"[..],
        b"\x1b[0J",
        b"\x1b[1J",
        b"\x1b[K",
        b"\x1b[2K",
    ] {
        assert_eq!(happened(&mut screen, part), [], "{part:?}");
    }
}

// As the library reads it: the first number says what is erased, and
// a private erase (`CSI ? 2 J`) is one it does not know.
#[test]
fn an_erase_goes_by_its_first_number_and_a_private_one_is_not_an_erase() {
    let mut screen = screen(10, 3);
    assert_eq!(
        happened(&mut screen, b"\x1b[3;2J"),
        [Happened::Cleared(Cleared::Scrollback)]
    );
    assert_eq!(
        happened(&mut screen, b"\x1b[2;3J"),
        [Happened::Cleared(Cleared::Screen)]
    );
    assert_eq!(happened(&mut screen, b"x\x1b[?2J"), []);
    assert_eq!(text(&screen)[0], "x", "and the library erased nothing");
}

// The library clears the screen when the 132-column mode is set or
// reset, and changes no width.
#[test]
fn the_column_mode_clears_the_screen_set_or_reset() {
    for mode in [&b"\x1b[?3h"[..], b"\x1b[?3l"] {
        let mut screen = screen(10, 3);
        let mut bytes = b"one\r\ntwo".to_vec();
        bytes.extend(mode);
        let all = told(&mut screen, &bytes);
        assert_eq!(all.len(), 1, "{mode:?}");
        assert_eq!(all[0].happened, Happened::Cleared(Cleared::Screen));
        assert_eq!(all[0].rows, BLANK);
    }
}

#[test]
fn a_reset_is_told_with_the_screen_empty() {
    let mut screen = screen(10, 3);
    let all = told(&mut screen, b"one\r\ntwo\x1bcthree");
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].happened, Happened::Reset);
    assert_eq!(all[0].rows, BLANK);
    assert_eq!(text(&screen), ["three", "", ""], "the cursor is home again");
}

#[test]
fn a_reset_on_the_alternate_screen_brings_the_main_screen_back_first() {
    let mut screen = screen(10, 3);
    let all = told(&mut screen, b"\x1b[?1049h\x1bc");
    let things: Vec<Happened> = all.into_iter().map(|told| told.happened).collect();
    assert_eq!(
        things,
        [
            Happened::Switched(Screen::Alternate),
            Happened::Switched(Screen::Main),
            Happened::Reset
        ]
    );
    assert_eq!(screen.in_front(), Screen::Main);
}

#[test]
fn mode_1049_switches_to_the_alternate_screen_and_back_with_the_main_screen_as_it_was() {
    let mut screen = screen(10, 3);
    let all = told(&mut screen, b"main\x1b[?1049h\x1b[Halt\x1b[?1049lmore");
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].happened, Happened::Switched(Screen::Alternate));
    assert_eq!(all[0].in_front, Screen::Alternate);
    assert_eq!(all[0].rows, BLANK, "the alternate screen starts empty");
    assert_eq!(all[1].happened, Happened::Switched(Screen::Main));
    assert_eq!(all[1].in_front, Screen::Main);
    assert_eq!(
        all[1].rows,
        ["main", "", ""],
        "and `alt` went with its screen"
    );
    assert_eq!(text(&screen)[0], "mainmore");
}

// As it would be had its program left by mode 1049, a new size in the
// meantime and all, but that nobody is told what they asked for.
#[test]
fn the_main_screen_put_back_by_whoever_feeds_is_as_a_program_leaves_it() {
    let there = b"one\r\ntwo\r\nthree\r\n\x1b[?1049h\x1b[?25l\x1b[Halt";
    let [mut asked, mut left] = [screen(10, 3), screen(10, 3)];
    for screen in [&mut asked, &mut left] {
        let _switched = happened(screen, there);
        let narrower = GridSize {
            columns: 4,
            rows: 3,
        };
        assert_eq!(screen.resize(narrower), []);
    }
    let mut feed = asked.feed(b"");
    assert!(feed.main_to_front());
    assert!(!feed.main_to_front(), "it is there already");
    assert_eq!(feed.step(), None);
    drop(feed);
    let _told = happened(&mut left, b"\x1b[?1049l");
    assert_eq!(asked.rows(), left.rows());
    assert_eq!(asked.cursor(), left.cursor());
    assert_eq!(asked.modes(), left.modes());
    assert_eq!(as_rows(asked.lift()), as_rows(left.lift()));
}

#[test]
fn a_switch_asked_for_twice_is_told_once_and_one_to_the_screen_in_front_not_at_all() {
    let mut screen = screen(10, 3);
    assert_eq!(happened(&mut screen, b"\x1b[?1049l"), []);
    assert_eq!(
        happened(&mut screen, b"\x1b[?1049h\x1b[?1049h"),
        [Happened::Switched(Screen::Alternate)]
    );
    assert_eq!(
        happened(&mut screen, b"\x1b[?1049l\x1b[?1049l"),
        [Happened::Switched(Screen::Main)]
    );
}

// The library knows mode 1049 and neither 47 nor 1047: it stays on
// the screen it was on, so no switch is told. Were it to learn them,
// this fails and each is told as 1049 is.
#[test]
fn modes_47_and_1047_switch_nothing_as_the_library_knows_neither() {
    for mode in ["47", "1047"] {
        let mut screen = screen(10, 3);
        let bytes = format!("main\x1b[?{mode}hstill\x1b[?{mode}l");
        assert_eq!(happened(&mut screen, bytes.as_bytes()), [], "{mode}");
        assert_eq!(screen.in_front(), Screen::Main);
        assert_eq!(text(&screen)[0], "mainstill");
    }
}

#[test]
fn a_batch_is_told_of_at_its_begin_and_at_its_end() {
    let mut screen = screen(10, 3);
    let all = told(&mut screen, b"a\x1b[?2026hb\x1b[?2026lc");
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].happened, Happened::Batch(Batch::Began));
    assert_eq!(all[0].rows[0], "a");
    assert_eq!(all[1].happened, Happened::Batch(Batch::Ended));
    assert_eq!(
        all[1].rows[0], "ab",
        "what the batch wrote is on the screen"
    );
    assert_eq!(text(&screen)[0], "abc");
}

// The library's own timer would keep these bytes back until the
// batch ended, 150 milliseconds passed or two mebibytes came.
#[test]
fn the_bytes_of_a_batch_that_never_ends_reach_the_screen_as_they_are_fed() {
    let mut screen = screen(20, 3);
    assert_eq!(
        happened(&mut screen, b"\x1b[?2026hnot held"),
        [Happened::Batch(Batch::Began)]
    );
    assert_eq!(text(&screen)[0], "not held");
    let all = told(&mut screen, b"\x1b]133;A\x07 at all");
    assert_eq!(all[0].happened, osc(b"133;A"), "and a mark inside is told");
    assert_eq!(all[0].rows[0], "not held");
    assert_eq!(text(&screen)[0], "not held at all");
}

#[test]
fn modes_set_in_one_sequence_are_told_in_the_order_written() {
    let mut screen = screen(10, 3);
    assert_eq!(
        happened(&mut screen, b"\x1b[?2026;1049;25h"),
        [
            Happened::Batch(Batch::Began),
            Happened::Switched(Screen::Alternate)
        ]
    );
    assert_eq!(
        happened(&mut screen, b"\x1b[?1049;2026l"),
        [
            Happened::Switched(Screen::Main),
            Happened::Batch(Batch::Ended)
        ]
    );
}

fn blank() -> Vec<String> {
    vec![String::new(); 3]
}

// One sequence is one stop: the library is fed all of it, and then
// each thing in it is told, in the order written, with the screen
// as the whole sequence left it. So a clear of the main screen that
// a switch follows is told with the alternate screen in front.
#[test]
fn a_clear_and_a_switch_in_one_set_of_modes_are_each_told_with_the_screen_at_its_last_byte() {
    let mut screen = screen(10, 3);
    assert_eq!(
        told(&mut screen, b"main\x1b[?3;1049halt"),
        [
            Told {
                happened: Happened::Cleared(Cleared::Screen),
                rows: blank(),
                in_front: Screen::Alternate,
            },
            Told {
                happened: Happened::Switched(Screen::Alternate),
                rows: blank(),
                in_front: Screen::Alternate,
            },
        ]
    );
    let back = told(&mut screen, b"\x1b[?1049l");
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].rows, blank(), "it was the main screen cleared");
}

#[test]
fn a_batch_and_a_switch_in_one_set_of_modes_are_each_told_with_the_screen_at_its_last_byte() {
    let mut screen = screen(10, 3);
    assert_eq!(
        told(&mut screen, b"main\x1b[?2026;1049halt"),
        [
            Told {
                happened: Happened::Batch(Batch::Began),
                rows: blank(),
                in_front: Screen::Alternate,
            },
            Told {
                happened: Happened::Switched(Screen::Alternate),
                rows: blank(),
                in_front: Screen::Alternate,
            },
        ]
    );
    let main = vec!["main".to_owned(), String::new(), String::new()];
    assert_eq!(
        told(&mut screen, b"\x1b[?1049;2026lmore"),
        [
            Told {
                happened: Happened::Switched(Screen::Main),
                rows: main.clone(),
                in_front: Screen::Main,
            },
            Told {
                happened: Happened::Batch(Batch::Ended),
                rows: main,
                in_front: Screen::Main,
            },
        ]
    );
}

// Without the `?` these are other modes (2026 is none at all).
#[test]
fn a_mode_that_is_not_private_is_nothing_to_tell() {
    let mut screen = screen(10, 3);
    assert_eq!(
        happened(&mut screen, b"\x1b[2026h\x1b[1049h\x1b[3h\x1b[4l"),
        []
    );
    assert_eq!(screen.in_front(), Screen::Main);
}
