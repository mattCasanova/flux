// What passes between a pane's box and its shell, by the order it happens in:
// no line is lost, and none runs twice.

use std::path::Path;
use std::time::Duration;

use flux_input::{Modifiers, NamedKey};
use flux_math::Size;
use flux_shell::LineKeys;
use flux_testscene::{named, typed};

use crate::box_pane::{ASKS_AFTER, Pane, broken, ctrl, ends, mark, opens, replies, runs, takes};
use crate::drive::WINDOW;
use crate::fakes::{hand_back_bytes, submit_bytes};
use crate::headers::mark_saying;

// The text stays until the shell says it has it, and the keys are the
// program's from the Enter on.
#[test]
fn an_enter_hands_the_line_over_once_and_the_box_is_empty_when_it_is_taken() {
    let mut pane = Pane::at_a_prompt();
    pane.types("cat");
    assert!(pane.enters());
    assert_eq!(pane.sent(), [submit_bytes(2, b"cat", None)]);
    assert_eq!((pane.text().as_str(), pane.caret()), ("cat", None));
    pane.types("x");
    pane.enters();
    assert_eq!(pane.sent(), [&b"x"[..], b"\r"], "the program's");
    assert_eq!(pane.text(), "cat");

    pane.writes(&takes(2));
    assert_eq!((pane.text().as_str(), pane.caret()), ("", None));
    pane.writes(&runs());
    pane.types("y");
    assert_eq!(pane.sent(), [b"y"]);
    pane.writes(&ends());
    assert_eq!((pane.text().as_str(), pane.caret()), ("", Some(0)));
    pane.types("z");
    assert_eq!((pane.text().as_str(), pane.sent().len()), ("z", 0));
}

// Which two keys is the shell's to say, as each shell's script binds its
// own: the box sends those, and knows no shell by name.
#[test]
fn an_ask_and_a_line_go_by_the_keys_the_panes_shell_says_it_takes() {
    let keys = LineKeys::of(Path::new("/usr/bin/fish"));
    assert_ne!(keys.hand_back(1, None), hand_back_bytes(1, None));
    let mut pane = Pane::whose_shell_takes(keys);
    pane.writes(&opens());
    pane.passes(ASKS_AFTER);
    assert_eq!(pane.sent(), [keys.hand_back(1, None)]);
    pane.writes(&replies(1, None, "line="));
    pane.types("cat");
    assert!(pane.enters());
    assert_eq!(pane.sent(), [keys.submit(2, b"cat", None)]);
    pane.writes(&takes(2));
    assert_eq!(pane.text(), "");
}

#[test]
fn an_enter_on_an_empty_box_is_a_line_of_nothing() {
    let mut pane = Pane::at_a_prompt();
    assert!(pane.enters());
    assert_eq!(pane.sent(), [submit_bytes(2, b"", None)]);
    pane.writes(&[&takes(2), "\r\n", &opens()].concat());
    assert_eq!(pane.caret(), Some(0));
}

#[test]
fn a_line_cut_on_its_way_or_refused_is_there_to_edit_and_is_not_sent_again() {
    for (said, is_open) in [("cut", true), ("not-at-a-prompt", false)] {
        let mut pane = Pane::at_a_prompt();
        pane.types("ls");
        pane.enters();
        pane.sent();
        let elsewhere = if is_open { String::new() } else { mark("S") };
        pane.writes(&[elsewhere, replies(2, None, said)].concat());
        assert_eq!(pane.text(), "ls", "{said}");
        assert_eq!(pane.caret().is_some(), is_open, "{said}");
        if !is_open {
            pane.types("done");
            assert_eq!(pane.sent().concat(), b"done", "a second prompt's");
            pane.writes(&["\r\n", &opens()].concat());
        }
        pane.passes(Duration::from_secs(1));
        let asked: Vec<Vec<u8>> = pane.sent();
        assert!(
            asked
                .iter()
                .all(|sent| !sent.windows(2).any(|part| part == b"ls"))
        );
        pane.types("x");
        assert_eq!((pane.text().as_str(), pane.caret()), ("lsx", Some(3)));
    }
}

// No word of it comes: its key was lost, or the shell hangs.
#[test]
fn a_line_with_no_reply_is_there_to_edit_once_an_ask_at_a_later_prompt_has_one() {
    let mut pane = Pane::at_a_prompt();
    pane.types("ls");
    pane.enters();
    pane.writes("job\r\n");
    pane.passes(Duration::from_secs(60));
    assert_eq!((pane.text().as_str(), pane.caret()), ("ls", None));
    pane.sent();
    pane.presses(typed("c"), ctrl());
    assert_eq!(pane.sent(), [[0x03]], "it reaches the shell");
    assert_eq!(pane.text(), "ls");
    // The shell hangs still at the first of these.
    for ask in [hand_back_bytes(3, None), hand_back_bytes(4, Some(3))] {
        pane.writes(&["\r\n", &opens()].concat());
        assert_eq!((pane.text().as_str(), pane.caret()), ("ls", None));
        pane.passes(ASKS_AFTER);
        assert_eq!(pane.sent(), [ask]);
    }
    pane.writes(&replies(4, None, "line="));
    assert_eq!((pane.text().as_str(), pane.caret()), ("ls", Some(2)));
    pane.enters();
    assert_eq!(pane.sent(), [submit_bytes(5, b"ls", None)]);
}

#[test]
fn what_was_on_the_shells_line_goes_in_front_and_the_caret_stays_on_its_character() {
    let mut pane = Pane::new();
    pane.writes(&opens());
    pane.passes(ASKS_AFTER);
    pane.types("two");
    pane.presses(named(NamedKey::ArrowLeft), Modifiers::default());
    pane.writes(&replies(1, None, "line=one%0A%09more%20"));
    assert_eq!(
        (pane.text().as_str(), pane.caret()),
        ("one\n        more two", Some(15))
    );
    pane.sent();
    pane.enters();
    let line = b"one\n\tmore two";
    assert_eq!(
        pane.sent(),
        [submit_bytes(2, line, None)],
        "it is in the line"
    );
}

// The shell puts it in front itself, as the line says which ask it had no
// reply to: what comes then is dropped, but for where the line is not taken.
#[test]
fn an_enter_before_the_reply_names_the_ask() {
    for (reply, left) in [(takes(2), ""), (replies(2, None, "cut"), "two")] {
        let mut pane = Pane::new();
        pane.writes(&opens());
        pane.passes(ASKS_AFTER);
        pane.types("two");
        pane.enters();
        assert_eq!(
            pane.sent(),
            [hand_back_bytes(1, None), submit_bytes(2, b"two", Some(1))]
        );
        pane.writes(&replies(1, None, "line=one"));
        assert_eq!(pane.text(), "two");
        pane.writes(&reply);
        assert_eq!(pane.text(), left);
        if !left.is_empty() {
            pane.passes(ASKS_AFTER);
            assert_eq!(pane.sent(), [hand_back_bytes(3, Some(1))]);
            pane.writes(&replies(3, None, "line=one"));
            assert_eq!(pane.text(), "onetwo");
        }
    }
}

// Else what lies there would be gone, as a submit takes its place.
#[test]
fn an_enter_before_the_ask_went_out_takes_it_along() {
    let mut pane = Pane::new();
    pane.writes(&opens());
    pane.types("two");
    pane.enters();
    let both = [hand_back_bytes(1, None), submit_bytes(2, b"two", Some(1))].concat();
    assert_eq!(pane.sent(), [both]);
    pane.passes(Duration::from_secs(1));
    assert_eq!(pane.sent(), [b""; 0]);
}

#[test]
fn a_line_too_long_to_say_is_left_to_the_shell_and_named_by_the_submit() {
    let mut pane = Pane::new();
    pane.writes(&opens());
    pane.passes(ASKS_AFTER);
    pane.writes(&replies(1, None, "line-too-long"));
    assert_eq!(pane.text(), "");
    pane.types("x");
    pane.sent();
    pane.enters();
    assert_eq!(pane.sent(), [submit_bytes(2, b"x", Some(1))]);
}

// What lies there is a person's.
#[test]
fn an_ask_that_was_cut_is_asked_again() {
    let mut pane = Pane::new();
    pane.writes(&opens());
    pane.passes(ASKS_AFTER);
    pane.writes(&mark_saying("R", "to=;last=;cut;"));
    pane.passes(ASKS_AFTER);
    assert_eq!(
        pane.sent(),
        [hand_back_bytes(1, None), hand_back_bytes(2, Some(1))]
    );
}

#[test]
fn a_shell_that_takes_nothing_leaves_the_line_in_the_box() {
    let mut pane = Pane::at_a_prompt();
    pane.types("ls");
    pane.desk.refuse(true);
    pane.enters();
    assert_eq!((pane.text().as_str(), pane.caret()), ("ls", Some(2)));
    pane.desk.refuse(false);
    pane.enters();
    assert_eq!(pane.sent(), [submit_bytes(2, b"ls", None)]);
}

fn asked_again(pane: &mut Pane, ask: Vec<u8>) {
    pane.passes(ASKS_AFTER);
    assert_eq!(pane.sent(), [ask]);
}

// A job's words landed in the word of it: it may have run, and only the shell
// knows.
#[test]
fn a_line_with_no_word_of_it_at_a_new_prompt_is_the_boxs_until_the_shell_says() {
    for (last_taken, left) in [(Some(2), ""), (None, "cat")] {
        let mut pane = Pane::at_a_prompt();
        pane.types("cat");
        pane.enters();
        pane.sent();
        pane.writes(&[&broken(&takes(2)), &runs(), &*ends()].concat());
        assert_eq!((pane.text().as_str(), pane.caret()), ("cat", None));
        asked_again(&mut pane, hand_back_bytes(3, None));
        assert_eq!((pane.text().as_str(), pane.caret()), ("cat", None));
        pane.writes(&replies(3, last_taken, "line="));
        assert_eq!(pane.text(), left);
        assert!(pane.caret().is_some());
        pane.enters();
        assert_eq!(pane.sent(), [submit_bytes(4, left.as_bytes(), None)]);
    }
}

// A shell that clears the screen before each prompt has them all in one place.
#[test]
fn a_prompt_with_nothing_written_since_the_last_is_another_all_the_same() {
    let mut pane = Pane::at_a_prompt();
    pane.enters();
    pane.writes(&[broken(&takes(2)), opens()].concat());
    pane.sent();
    asked_again(&mut pane, hand_back_bytes(3, None));
    pane.writes(&replies(3, Some(2), "line="));
    assert_eq!(pane.caret(), Some(0));
    pane.writes(&opens());
    asked_again(&mut pane, hand_back_bytes(4, None));
}

// It lies behind a line typed ahead, and what was on the shell's line stands
// in front of it: the shell has kept that.
#[test]
fn a_line_behind_one_typed_ahead_is_settled_with_all_that_stood_before_it() {
    let word_of_it = takes(2);
    let (ran, did_not) = (Some(2), None);
    for (first, asked, left) in [
        (Some(&word_of_it), replies(3, ran, "line="), ""),
        (None, replies(3, ran, "line="), ""),
        (None, replies(3, ran, "line=typed"), "typed"),
        (None, replies(3, did_not, "line=one"), "onetwo"),
    ] {
        let mut pane = Pane::new();
        pane.writes(&opens());
        pane.passes(ASKS_AFTER);
        pane.types("two");
        pane.enters();
        pane.sent();
        pane.writes(&replies(1, None, "line=one"));
        pane.writes(&[&runs(), &*ends()].concat());
        assert_eq!((pane.text().as_str(), pane.caret()), ("two", None));
        if let Some(word) = first {
            pane.writes(word);
            assert_eq!(pane.text(), "");
            pane.writes(&[&runs(), &*ends()].concat());
            asked_again(&mut pane, hand_back_bytes(3, None));
        } else {
            asked_again(&mut pane, hand_back_bytes(3, Some(1)));
        }
        pane.writes(&asked);
        assert_eq!(pane.text(), left);
        assert!(pane.caret().is_some());
    }
}

// The ask is behind the line, and what it was handed must not be let go.
#[test]
fn an_ask_sent_before_the_word_of_a_line_is_named_by_the_next() {
    let mut pane = Pane::at_a_prompt();
    pane.types("cat");
    pane.enters();
    pane.writes(&[&runs(), &*ends()].concat());
    pane.passes(ASKS_AFTER);
    pane.sent();
    pane.writes(&takes(2));
    assert_eq!(pane.text(), "");
    pane.writes(&[&runs(), &*ends()].concat());
    asked_again(&mut pane, hand_back_bytes(4, Some(3)));
    // Too late: the one sent since names it, and is given the same.
    pane.writes(&replies(3, Some(2), "line=ls"));
    assert_eq!(pane.text(), "");
    pane.writes(&replies(4, Some(2), "line=ls%20-l"));
    assert_eq!(pane.text(), "ls -l");
}

#[test]
fn a_second_enter_is_the_programs_at_this_prompt_and_at_the_next_until_it_is_settled() {
    let mut pane = Pane::at_a_prompt();
    pane.types("cat");
    pane.enters();
    pane.enters();
    pane.writes(&[&runs(), &*ends()].concat());
    pane.enters();
    let sent = [&*submit_bytes(2, b"cat", None), b"\r", b"\r"];
    assert_eq!(pane.sent(), sent, "one line is out, and no other");
    asked_again(&mut pane, hand_back_bytes(3, None));
    pane.writes(&replies(3, None, "line="));
    pane.enters();
    assert_eq!(pane.sent(), [submit_bytes(4, b"cat", None)]);
}

// Its bytes lie on the shell's line, which was asked for at this prompt
// already.
#[test]
fn what_is_typed_past_the_box_at_an_open_prompt_is_asked_for_before_the_next_line() {
    let small = Size::new(1000.0, 34.0 + 50.0);
    for hides in ["a small window", "the alternate screen", "a line cut"] {
        for enters_at_once in [false, true] {
            let mut pane = Pane::at_a_prompt();
            pane.types("a");
            let next = match hides {
                "a small window" => {
                    pane.resizes(small);
                    pane.types("b");
                    pane.resizes(WINDOW.size);
                    2
                }
                "the alternate screen" => {
                    pane.writes("\x1b[?1049h");
                    pane.types("b");
                    pane.writes("\x1b[?1049l");
                    2
                }
                _ => {
                    pane.enters();
                    pane.types("b");
                    pane.writes(&replies(2, None, "cut"));
                    3
                }
            };
            assert_eq!(pane.sent().pop(), Some(b"b".to_vec()), "{hides}");
            assert_eq!((pane.text().as_str(), pane.caret()), ("a", Some(1)));
            let ask = hand_back_bytes(next, None);
            if enters_at_once {
                pane.enters();
                let line = submit_bytes(next + 1, b"a", Some(next));
                assert_eq!(pane.sent(), [[ask, line].concat()], "{hides}");
            } else {
                asked_again(&mut pane, ask);
                pane.writes(&replies(next, None, "line=b"));
                assert_eq!(pane.text(), "ba", "{hides}");
                pane.passes(Duration::from_secs(1));
                assert_eq!(pane.sent(), [b""; 0], "once, {hides}");
            }
        }
    }
}

#[test]
fn what_no_shell_took_is_not_asked_for() {
    let mut pane = Pane::at_a_prompt();
    pane.writes("\x1b[?1049h");
    pane.desk.refuse(true);
    pane.types("b");
    pane.desk.refuse(false);
    pane.writes("\x1b[?1049l");
    pane.passes(ASKS_AFTER);
    assert_eq!(pane.sent(), [b""; 0]);
}

// One take holds the end of one prompt and the opening of the next.
#[test]
fn an_ask_due_at_a_prompt_is_not_due_at_the_next_until_that_has_been_open_as_long() {
    let mut pane = Pane::new();
    pane.writes(&opens());
    pane.passes(ASKS_AFTER / 2);
    pane.writes(&[&runs(), &*ends()].concat());
    assert_eq!(pane.router.next_wake(pane.now), Some(pane.now + ASKS_AFTER));
    pane.passes(ASKS_AFTER / 2);
    assert_eq!(pane.sent(), [b""; 0]);
    pane.passes(ASKS_AFTER / 2);
    assert_eq!(pane.sent(), [hand_back_bytes(1, None)]);
}
