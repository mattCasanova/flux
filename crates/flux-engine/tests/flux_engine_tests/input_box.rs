// The box at a pane's foot: who has the keys, what they do there, and what is
// drawn of it.

use std::path::PathBuf;
use std::time::Duration;

use flux_clipboard::Held;
use flux_engine::News;
use flux_input::{Composed, Composing, Input, Modifiers, NamedKey, Wheel};
use flux_keys::Action;
use flux_math::{Point, Rect, Size};
use flux_testlog::logged;
use flux_testscene::{named, typed};

use crate::box_pane::{
    ASKS_AFTER, DIMS_AFTER, Pane, ctrl, ends, mark, opens, replies, runs, takes,
};
use crate::drive::{WINDOW, any_moment, click, every_pane, handed, places};
use crate::fakes::hand_back_bytes;

#[test]
fn a_prompt_open_for_a_moment_is_asked_once_what_lies_on_its_line() {
    let mut pane = Pane::new();
    assert!(pane.line().is_some(), "a marked pane has its box at once");
    pane.writes("motd\r\n");
    pane.writes(&opens());
    assert_eq!(pane.router.next_wake(pane.now), Some(pane.now + ASKS_AFTER));
    assert!(!pane.passes(ASKS_AFTER / 2));
    assert_eq!(pane.sent(), [b""; 0]);
    pane.passes(ASKS_AFTER / 2);
    assert_eq!(pane.sent(), [hand_back_bytes(1, None)]);
    pane.writes("a job's words");
    pane.writes(&replies(1, None, "line="));
    pane.passes(Duration::from_secs(9));
    assert_eq!(pane.sent(), [b""; 0], "once a prompt");
    assert_eq!(pane.router.next_wake(pane.now), None);

    pane.writes(&["\r\n", &opens()].concat());
    pane.passes(ASKS_AFTER);
    assert_eq!(pane.sent(), [hand_back_bytes(2, None)]);
}

// A whole line typed ahead: its command starts at once.
#[test]
fn a_prompt_left_within_the_moment_is_not_asked_anything() {
    let mut pane = Pane::new();
    pane.writes(&opens());
    pane.writes(&["ls", &runs()].concat());
    pane.passes(ASKS_AFTER);
    assert_eq!(pane.sent(), [b""; 0]);
    pane.writes(&ends());
    pane.passes(ASKS_AFTER);
    assert_eq!(pane.sent(), [hand_back_bytes(1, None)]);
}

#[test]
fn typing_at_an_open_prompt_is_the_boxs_and_none_of_it_reaches_the_shell() {
    let mut pane = Pane::at_a_prompt();
    pane.types("git  status");
    assert_eq!(
        (pane.text().as_str(), pane.caret()),
        ("git  status", Some(11))
    );
    for (key, held, text, caret) in [
        (
            named(NamedKey::ArrowLeft),
            Modifiers::default(),
            "git  status",
            10,
        ),
        (
            named(NamedKey::Backspace),
            Modifiers::default(),
            "git  stats",
            9,
        ),
        (
            named(NamedKey::Delete),
            Modifiers::default(),
            "git  stat",
            9,
        ),
        (typed("a"), ctrl(), "git  stat", 0),
        (typed("e"), ctrl(), "git  stat", 9),
        (typed("w"), ctrl(), "git  ", 5),
        (typed("x"), Modifiers::default(), "git  x", 6),
        (named(NamedKey::Home), Modifiers::default(), "git  x", 0),
        (typed("d"), ctrl(), "it  x", 0),
        (named(NamedKey::End), Modifiers::default(), "it  x", 5),
        (named(NamedKey::ArrowLeft), Modifiers::default(), "it  x", 4),
        (typed("k"), ctrl(), "it  ", 4),
        (typed("u"), ctrl(), "", 0),
    ] {
        assert!(pane.presses(key.clone(), held), "{key:?}");
        assert_eq!(pane.text(), text.trim_end(), "{key:?}");
        assert_eq!(pane.caret(), Some(caret), "{key:?}");
    }
    assert_eq!(pane.sent(), [b""; 0]);
}

#[test]
fn a_key_that_is_no_use_to_the_box_is_nobodys_and_draws_nothing() {
    let mut pane = Pane::at_a_prompt();
    pane.types("ls");
    let none = Modifiers::default();
    for (key, held) in [
        (named(NamedKey::Tab), none),
        (named(NamedKey::ArrowUp), none),
        (named(NamedKey::ArrowDown), none),
        (named(NamedKey::Escape), none),
        (named(NamedKey::F5), none),
        (named(NamedKey::Enter), ctrl()),
        (typed("g"), ctrl()),
        (typed("d"), ctrl()),
    ] {
        assert!(!pane.presses(key.clone(), held), "{key:?}");
    }
    assert_eq!((pane.text().as_str(), pane.sent().len()), ("ls", 0));
}

#[test]
fn the_shells_three_keys_are_sent_it_and_an_interrupt_empties_the_box() {
    let mut pane = Pane::at_a_prompt();
    pane.types("ls");
    pane.presses(typed("l"), ctrl());
    assert_eq!(
        (pane.text().as_str(), pane.sent()),
        ("ls", vec![vec![0x0c]])
    );
    pane.presses(typed("c"), ctrl());
    assert_eq!((pane.text().as_str(), pane.sent()), ("", vec![vec![0x03]]));
    assert_eq!(pane.caret(), Some(0), "and the keys are its own still");
    pane.presses(typed("d"), ctrl());
    assert_eq!(pane.sent(), [[0x04]]);
}

// Too soon to be seen: a quick command changes no color.
#[test]
fn a_box_is_dim_only_once_it_has_been_without_the_keys_for_a_moment() {
    let mut pane = Pane::at_a_prompt();
    pane.types("ls");
    pane.enters();
    assert!(!pane.is_dim());
    assert_eq!(pane.router.next_wake(pane.now), Some(pane.now + DIMS_AFTER));
    assert!(!pane.passes(DIMS_AFTER / 2));
    assert!(!pane.is_dim() && pane.caret().is_none());
    assert!(pane.passes(DIMS_AFTER / 2));
    assert!(pane.is_dim());
    assert!(!pane.passes(DIMS_AFTER), "once");
    pane.writes(&["\r\n", &opens()].concat());
    assert!(!pane.is_dim());

    let mut quick = Pane::at_a_prompt();
    quick.types("ls");
    quick.enters();
    quick.writes(&[&*takes(2), &runs(), "a\r\n", &ends()].concat());
    assert_eq!(
        quick.router.next_wake(quick.now),
        Some(quick.now + ASKS_AFTER),
        "for its ask, and for no color"
    );
}

#[test]
fn a_paste_goes_in_at_the_caret_with_its_lines_and_files_by_their_paths() {
    let mut pane = Pane::at_a_prompt();
    pane.types("ab");
    pane.presses(named(NamedKey::ArrowLeft), Modifiers::default());
    pane.board.hold(Held::Text("1\r\n2\n\t3".to_owned()));
    pane.router.run(Action::Paste, handed(pane.now));
    assert_eq!(
        (pane.text().as_str(), pane.caret_at()),
        ("a1\n2\n        3b", Some((9, 2)))
    );
    pane.board
        .hold(Held::Files(vec![PathBuf::from("/tmp/a b")]));
    pane.router.run(Action::Paste, handed(pane.now));
    assert_eq!(pane.text(), "a1\n2\n        3/tmp/a\\ b b");
    assert_eq!(pane.sent(), [b""; 0]);

    pane.enters();
    pane.sent();
    pane.board.hold(Held::Text("x".to_owned()));
    pane.router.run(Action::Paste, handed(pane.now));
    assert_eq!(pane.sent(), [b"x"], "the program's, as the keys are");
}

fn composing(text: &str) -> Input {
    Input::Composing(Composing {
        text: text.to_owned(),
        marked: Some(text.len()..text.len()),
    })
}

#[test]
fn text_being_composed_is_at_the_boxs_caret_and_the_window_is_told_where_that_is() {
    let mut pane = Pane::at_a_prompt();
    let area = |of: &Pane| of.router.caret_area(handed(of.now));
    let (_, place) = places(&pane.router, WINDOW.size)[0];
    // Of a cell 8 by 16 with 9 points under it, after the mark's two.
    let at = |column: f32, wide: f32| {
        let top = place.bottom() - 25.0;
        Some(Rect::new(
            place.origin.x + (2.0 + column) * 8.0,
            top,
            wide * 8.0,
            16.0,
        ))
    };
    pane.types("ab");
    assert_eq!(area(&pane), at(2.0, 1.0));
    assert!(pane.gives(composing("\u{304b}")));
    assert_eq!(pane.text(), "ab\u{304b}");
    assert_eq!((pane.caret(), area(&pane)), (Some(4), at(2.0, 2.0)));
    assert!(pane.gives(Input::Composed(Composed {
        text: "\u{6f22}".to_owned(),
    })));
    assert_eq!(
        (pane.text().as_str(), pane.caret()),
        ("ab\u{6f22}", Some(4))
    );
    assert_eq!(pane.sent(), [b""; 0]);

    assert!(pane.gives(composing("x")));
    pane.gives(Input::FocusLost);
    assert_eq!(pane.text(), "ab\u{6f22}", "it is dropped with the keyboard");
    pane.gives(Input::FocusGained);
    pane.enters();
    assert_eq!(area(&pane), None, "the keys are the program's");
}

#[test]
fn a_press_on_a_box_gives_its_pane_the_focus_and_each_pane_has_its_own_text() {
    let mut pane = Pane::at_a_prompt();
    pane.types("left");
    pane.router.run(Action::SplitRight, handed(pane.now));
    let right = every_pane(&pane.router)[1];
    pane.desk.feed(right, opens().as_bytes());
    let _drawn = pane.router.hear(News::Shell(right), handed(pane.now));
    pane.types("right");
    assert_eq!(pane.text(), "right");
    let (_, place) = places(&pane.router, WINDOW.size)[0];
    let on_its_box = Point::new(place.origin.x + 50.0, place.bottom() - 12.0);
    click(&mut pane.router, on_its_box);
    let focus = pane.router.tabs().current_tab().map(flux_mux::Tab::focus);
    assert_eq!(focus, Some(pane.id));
    pane.types("er");
    assert_eq!(pane.text(), "right", "the other pane's is as it was");
    pane.router.run(Action::NewTab, handed(pane.now));
    pane.router.run(Action::PrevTab, handed(pane.now));
    pane.enters();
    let sent = pane.sent();
    let line = sent.last().expect("a submit");
    assert!(line.windows(6).any(|part| part == b"lefter"), "{sent:?}");
}

#[test]
fn the_wheel_over_the_box_goes_through_the_panes_lines_and_an_enter_ends_that() {
    let mut pane = Pane::at_a_prompt();
    let listing = "x\r\n".repeat(100);
    pane.writes(&[&*runs(), &listing, &ends()].concat());
    let (_, place) = places(&pane.router, WINDOW.size)[0];
    let on_its_box = Point::new(place.origin.x + 50.0, place.bottom() - 12.0);
    pane.gives(Input::PointerMoved(on_its_box));
    assert!(pane.gives(Input::Wheel(Wheel::Lines { x: 0.0, y: 3.0 })));
    pane.types("ls");
    assert_eq!(pane.desk.rested(), [], "typing moves nothing");
    pane.enters();
    assert_eq!(pane.desk.rested(), [pane.id]);
}

// Keys never go to a box nobody sees.
#[test]
fn with_no_box_in_view_the_keys_are_the_programs() {
    let mut pane = Pane::at_a_prompt();
    pane.types("a");
    pane.writes("\x1b[?1049h");
    assert!(pane.line().is_none());
    pane.types("b");
    assert_eq!(pane.sent(), [b"b"]);
    pane.writes("\x1b[?1049l");
    pane.types("c");
    assert_eq!((pane.text().as_str(), pane.sent().len()), ("ac", 0));
    // Three rows, and a part of the box over the last two and more.
    pane.resizes(Size::new(1000.0, 34.0 + 50.0));
    assert!(pane.line().is_none());
    pane.types("d");
    assert_eq!(pane.sent(), [b"d"]);
}

#[test]
fn a_box_behind_another_tab_is_asked_for_once_it_is_in_front() {
    let mut pane = Pane::new();
    pane.router.run(Action::NewTab, handed(pane.now));
    pane.writes(&opens());
    pane.passes(Duration::from_secs(5));
    assert_eq!(pane.sent(), [b""; 0]);
    pane.router.run(Action::PrevTab, handed(pane.now));
    pane.passes(Duration::ZERO);
    assert_eq!(pane.sent(), [hand_back_bytes(1, None)]);
}

#[test]
fn no_line_of_the_log_and_no_router_printed_holds_what_is_in_a_box() {
    let (printed, lines) = logged(|| {
        let mut pane = Pane::new();
        pane.writes(&opens());
        pane.passes(ASKS_AFTER);
        pane.writes(&replies(1, None, "line=secret%FF"));
        pane.types("covert");
        pane.gives(composing("unsaid"));
        let composed = format!("{:?}", pane.router);
        pane.gives(composing(""));
        pane.enters();
        let waiting = format!("{:?}", pane.router);
        pane.writes(&replies(2, None, "cut"));
        pane.writes(&takes(9));
        [composed, waiting]
    });
    for text in printed.iter().chain(lines.iter().map(|(_, line)| line)) {
        for unsaid in ["secret", "covert", "unsaid"] {
            assert!(!text.contains(unsaid), "{unsaid} is in {text}");
        }
    }
    assert!(lines.iter().any(|(_, line)| line.contains("is no text")));
    assert!(
        lines
            .iter()
            .any(|(_, line)| line.contains("what was not sent"))
    );
}

#[test]
fn a_pane_with_no_shell_marks_has_no_box_and_its_shell_has_every_key() {
    let (mut router, desk) = crate::drive::on_a_desk();
    let pane = every_pane(&router)[0];
    desk.feed(pane, opens().as_bytes());
    let _heard = router.hear(News::Shell(pane), any_moment());
    let _typed = router.input(Input::Key(typed("a")), any_moment());
    assert_eq!(desk.sent(), [(pane, b"a".to_vec())]);
}

#[test]
fn typing_before_the_first_prompt_stays_in_the_box() {
    let mut pane = Pane::new();
    pane.types("ls");
    assert_eq!(pane.text(), "ls");
    assert_eq!(pane.sent(), [b""; 0]);
    pane.enters();
    assert_eq!(pane.sent(), [b""; 0], "the line waits for the prompt");
    pane.writes(&opens());
    assert_eq!(pane.sent().len(), 1, "then it goes to the shell");
}

#[test]
fn a_shell_that_reads_keys_before_its_first_prompt_is_typed_to() {
    let mut pane = Pane::new();
    pane.writes("Password: ");
    pane.desk.asks_for_a_line(pane.id, true);
    let _heard = pane.router.hear(News::Shell(pane.id), handed(pane.now));
    pane.types("x");
    assert_eq!(pane.sent(), [b"x"]);
    pane.desk.asks_for_a_line(pane.id, false);
    pane.writes(&opens());
    pane.types("y");
    assert_eq!((pane.text().as_str(), pane.sent().len()), ("y", 0));
}

#[test]
fn a_line_that_waited_goes_when_the_line_editor_takes_the_terminal() {
    let mut pane = Pane::new();
    pane.types("ls");
    pane.enters();
    assert_eq!(pane.sent(), [b""; 0], "the line waits for the prompt");
    pane.writes(&mark("A"));
    pane.desk.reads_keys(pane.id, true);
    let _heard = pane.router.hear(News::Shell(pane.id), handed(pane.now));
    assert_eq!(pane.sent(), [b""; 0], "the prompt is not open yet");
    pane.writes(&mark("B"));
    assert_eq!(pane.sent().len(), 1, "then it goes to the shell");
}

// News of the start of the prompt, and of the line editor taking the
// terminal, may still be on its way when the next key is typed.
#[test]
fn keys_stay_in_the_box_when_the_line_editor_takes_the_terminal_before_news() {
    let mut pane = Pane::new();
    pane.desk.feed(pane.id, mark("A").as_bytes());
    pane.desk.reads_keys(pane.id, true);
    pane.types("ls");
    assert_eq!((pane.text().as_str(), pane.sent().len()), ("ls", 0));
    pane.enters();
    assert_eq!(pane.sent(), [b""; 0], "the line waits for the prompt");
    pane.writes(&mark("B"));
    assert_eq!(pane.sent().len(), 1, "then it goes to the shell");
}

#[test]
fn a_question_asked_before_news_of_it_is_typed_to() {
    let mut pane = Pane::new();
    pane.desk.feed(pane.id, b"Password: ");
    pane.desk.asks_for_a_line(pane.id, true);
    pane.types("x");
    assert_eq!(pane.sent(), [b"x"]);
}

// The line editor may take the terminal before its prompt's start has
// been taken: with nothing shown yet, that is no question.
#[test]
fn keys_stay_in_the_box_when_the_terminal_is_taken_before_anything_is_shown() {
    let mut pane = Pane::new();
    pane.desk.reads_keys(pane.id, true);
    pane.types("ls");
    assert_eq!((pane.text().as_str(), pane.sent().len()), ("ls", 0));
    pane.enters();
    assert_eq!(pane.sent(), [b""; 0], "the line waits for the prompt");
    pane.desk.reads_keys(pane.id, false);
    pane.writes(&opens());
    assert_eq!(pane.sent().len(), 1, "then it goes to the shell");
}

// Startup text may already be on the screen when the line editor takes
// the terminal, before the prompt's start has been taken. That is no
// question: a question reads a line and echoes nothing.
#[test]
fn keys_stay_in_the_box_when_the_line_editor_takes_the_terminal_after_startup_text() {
    let mut pane = Pane::new();
    pane.writes("motd\r\n");
    pane.desk.reads_keys(pane.id, true);
    let _heard = pane.router.hear(News::Shell(pane.id), handed(pane.now));
    pane.types("ls");
    assert_eq!((pane.text().as_str(), pane.sent().len()), ("ls", 0));
    pane.enters();
    assert_eq!(pane.sent(), [b""; 0], "the line waits for the prompt");
    pane.desk.reads_keys(pane.id, false);
    pane.writes(&opens());
    assert_eq!(pane.sent().len(), 1, "then it goes to the shell");
}

#[test]
fn a_question_asked_after_startup_text_is_typed_to() {
    let mut pane = Pane::new();
    pane.writes("motd\r\n");
    pane.writes("Password: ");
    pane.desk.asks_for_a_line(pane.id, true);
    let _heard = pane.router.hear(News::Shell(pane.id), handed(pane.now));
    pane.types("x");
    assert_eq!(pane.sent(), [b"x"]);
}

#[test]
fn keys_stay_in_the_box_when_the_line_editor_takes_the_terminal_after_the_prompt_starts() {
    let mut pane = Pane::new();
    pane.writes("motd\r\n");
    pane.writes(&mark("A"));
    pane.desk.reads_keys(pane.id, true);
    let _heard = pane.router.hear(News::Shell(pane.id), handed(pane.now));
    pane.types("ls");
    assert_eq!((pane.text().as_str(), pane.sent().len()), ("ls", 0));
}
