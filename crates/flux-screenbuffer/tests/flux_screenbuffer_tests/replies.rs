use flux_screenbuffer::Happened;
use flux_testlog::logged_by;
use log::Level;

use flux_screenbuffer::Screen;

use crate::helpers::{Told, happened, osc, replied, screen, text, told};

#[test]
fn the_cursors_place_is_answered_with_the_screen_at_the_question() {
    let mut screen = screen(20, 4);
    let all = told(&mut screen, b"ab\r\ncde\x1b[6nfgh");
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].happened, replied(b"\x1b[2;4R"), "row 2, column 4");
    assert_eq!(all[0].rows[1], "cde", "and `fgh` is not yet there");
    assert_eq!(text(&screen)[1], "cdefgh");
}

// Each question the library answers, and its answer: what the
// terminal is, by each way of asking; that it is well; the state of
// a private mode and of a public one; and the screen's size in cells.
#[test]
fn each_question_the_library_answers_is_answered_at_its_own_byte_and_nothing_is_said() {
    let questions: [(&[u8], &[u8]); 7] = [
        (b"\x1b[c", b"\x1b[?6c"),
        (b"\x1b[>c", b"\x1b[>0;2600;1c"),
        (b"\x1bZ", b"\x1b[?6c"),
        (b"\x1b[5n", b"\x1b[0n"),
        (b"\x1b[?25$p", b"\x1b[?25;1$y"),
        (b"\x1b[4$p", b"\x1b[4;2$y"),
        (b"\x1b[18t", b"\x1b[8;4;20t"),
    ];
    for (question, answer) in questions {
        let mut screen = screen(20, 4);
        let mut bytes = b"before".to_vec();
        bytes.extend(question);
        bytes.extend(b"after");
        let (all, lines) = logged_by(|| told(&mut screen, &bytes));
        assert_eq!(all.len(), 1, "{question:?}");
        assert_eq!(all[0].happened, replied(answer), "{question:?}");
        assert_eq!(all[0].rows[0], "before", "{question:?}");
        let said: Vec<_> = lines
            .iter()
            .filter(|line| line.level <= Level::Warn)
            .collect();
        assert!(said.is_empty(), "{question:?}: {said:?}");
    }
}

// The library has no answer to this one, so the screen gives it: the
// name a shell is told too, and Flux's version, as xterm words it.
#[test]
fn the_terminals_name_and_version_are_answered_at_the_question_and_nothing_is_said() {
    let answer = format!("\x1bP>|Flux {}\x1b\\", env!("CARGO_PKG_VERSION"));
    assert_eq!(flux_screenbuffer::TERM_PROGRAM, "Flux");
    assert_eq!(
        flux_screenbuffer::TERM_PROGRAM_VERSION,
        env!("CARGO_PKG_VERSION")
    );
    for question in [&b"\x1b[>q"[..], b"\x1b[>0q"] {
        let mut screen = screen(20, 4);
        let mut bytes = b"before".to_vec();
        bytes.extend(question);
        bytes.extend(b"after");
        let (all, lines) = logged_by(|| told(&mut screen, &bytes));
        assert_eq!(all.len(), 1, "{question:?}");
        assert_eq!(all[0].happened, replied(answer.as_bytes()), "{question:?}");
        assert_eq!(all[0].rows[0], "before", "{question:?}");
        assert_eq!(text(&screen)[0], "beforeafter", "{question:?}");
        let said: Vec<_> = lines
            .iter()
            .filter(|line| line.level <= Level::Warn)
            .collect();
        assert!(said.is_empty(), "{question:?}: {said:?}");
    }
}

// The same last byte with another number asks something Flux has no
// answer to, and with a space before it sets the cursor's shape.
#[test]
fn what_only_looks_like_the_question_of_the_name_is_not_answered() {
    for not_it in [&b"\x1b[>1q"[..], b"\x1b[q", b"\x1b[2 q", b"\x1b[?q"] {
        let mut screen = screen(20, 4);
        assert_eq!(happened(&mut screen, not_it), [], "{not_it:?}");
    }
}

// It is asked beside the other questions of what the terminal is, and
// a program reads the answers in the order it asked.
#[test]
fn the_name_is_answered_in_order_with_what_the_library_answers() {
    let mut screen = screen(20, 4);
    let name = format!("\x1bP>|Flux {}\x1b\\", env!("CARGO_PKG_VERSION"));
    assert_eq!(
        happened(&mut screen, b"\x1b[c\x1b[>q\x1b[>c\x1b[>q\x1b[5n"),
        [
            replied(b"\x1b[?6c"),
            replied(name.as_bytes()),
            replied(b"\x1b[>0;2600;1c"),
            replied(name.as_bytes()),
            replied(b"\x1b[0n"),
        ]
    );
}

#[test]
fn every_answer_is_given_in_order_with_what_else_happens_and_none_is_lost() {
    let mut screen = screen(20, 4);
    let bytes = b"\x1b[6n\x1b]133;A\x07x\x1b[6n\x1b[5n\x1b[2J\x1b[6n";
    assert_eq!(
        happened(&mut screen, bytes),
        [
            replied(b"\x1b[1;1R"),
            osc(b"133;A"),
            replied(b"\x1b[1;2R"),
            replied(b"\x1b[0n"),
            Happened::Cleared(flux_screenbuffer::Cleared::Screen),
            replied(b"\x1b[1;2R"),
        ]
    );
}

#[test]
fn a_hundred_questions_in_one_feed_get_a_hundred_answers() {
    let mut screen = screen(20, 4);
    let bytes = b"\x1b[5n".repeat(100);
    assert_eq!(
        happened(&mut screen, &bytes),
        vec![replied(b"\x1b[0n"); 100]
    );
}

#[test]
fn a_question_split_across_two_feeds_is_answered_once_when_its_end_comes() {
    let mut screen = screen(20, 4);
    assert_eq!(happened(&mut screen, b"abc\x1b[6"), []);
    assert_eq!(happened(&mut screen, b"n"), [replied(b"\x1b[1;4R")]);
}

#[test]
fn a_mode_asked_about_in_bytes_split_anywhere_is_answered_once_at_its_last_byte() {
    let bytes = b"ab\x1b[?25$pcd";
    for at in 0..=bytes.len() {
        let mut screen = screen(20, 2);
        let mut all = told(&mut screen, &bytes[..at]);
        all.extend(told(&mut screen, &bytes[at..]));
        assert_eq!(
            all,
            [Told {
                happened: replied(b"\x1b[?25;1$y"),
                rows: vec!["ab".to_owned(), String::new()],
                in_front: Screen::Main,
            }],
            "split at {at}"
        );
        assert_eq!(text(&screen)[0], "abcd", "split at {at}");
    }
}

// The library asks whoever holds it for a color, and the screen
// holds none. The question is told as any OSC is, for whoever is
// told to answer from: an answer from the screen too would be a
// second one.
#[test]
fn a_question_about_a_color_is_told_as_its_osc_and_the_screen_answers_it_nothing() {
    let mut screen = screen(20, 4);
    for question in ["10;?", "11;?", "12;?", "4;1;?", "4;1;?;232;?", "10;?;?;?"] {
        let bytes = format!("\x1b]{question}\x07");
        assert_eq!(
            happened(&mut screen, bytes.as_bytes()),
            [osc(question.as_bytes())],
            "{question}"
        );
    }
}

#[test]
fn a_sequence_that_ends_as_a_question_does_and_asks_nothing_tells_nothing() {
    let mut screen = screen(20, 4);
    assert_eq!(
        happened(&mut screen, b"a\x1b[22;2t\x1b[1c\x1b[9n\x1b[?ub"),
        []
    );
    assert_eq!(text(&screen)[0], "ab");
}
