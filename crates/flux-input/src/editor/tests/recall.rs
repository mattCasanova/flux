//! Tests of walking the history: back to the draft past the newest
//! command, and leaving the walk.

use super::*;

/// Newer from the newest command is the draft again, and the walk
/// is over; newer from there changes nothing.
#[test]
fn past_the_newest_command_the_draft_comes_back() {
    let mut e = with_commands(&["one", "two"]);
    e.insert_str("draft");
    e.history_prev();
    e.history_prev();
    assert_eq!((e.buffer(), e.history_cursor()), ("one", Some(0)));
    for (wanted, place) in [("two", Some(1)), ("draft", None), ("draft", None)] {
        e.history_next();
        assert_eq!((e.buffer(), e.history_cursor()), (wanted, place));
        assert_eq!(e.cursor(), wanted.len());
    }
}

/// Leaving a walk puts the draft back; with no walk and no search
/// there is nothing to leave, and the line stays.
#[test]
fn leaving_a_walk_puts_the_draft_back() {
    let mut e = with_commands(&["one", "two"]);
    e.insert_str("draft");
    e.cancel_history_recall();
    assert_eq!((e.buffer(), e.cursor()), ("draft", 5), "no walk to leave");
    e.history_prev();
    assert_eq!(e.buffer(), "two");
    e.cancel_history_recall();
    assert_eq!((e.buffer(), e.cursor()), ("draft", 5));
    assert!(!e.is_in_history_recall());
}
