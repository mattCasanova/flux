//! Tests of what the box offers after its cursor, the rest of a past
//! command, and of taking it: all of it, or a word at a time.

use super::*;

/// An editor over `commands` with `text` typed, the cursor at its
/// end.
fn typed(commands: &[&str], text: &str) -> InputEditor {
    let mut editor = with_commands(commands);
    editor.insert_str(text);
    editor
}

/// Offered only with the cursor at the end of the line, and only once
/// something is typed. Taking with nothing offered changes nothing.
#[test]
fn it_is_offered_only_with_the_cursor_at_the_end() {
    assert_eq!(with_commands(&["ls"]).suggestion(), None, "nothing typed");
    let mut e = typed(&["git status"], "git st");
    assert_eq!(e.suggestion().as_deref(), Some("atus"));
    e.move_left();
    assert_eq!(e.suggestion(), None);
    assert!(!e.take_suggestion());
    assert!(!e.take_suggested_word());
    assert_eq!((e.buffer(), e.cursor()), ("git st", 5));
    e.end();
    assert_eq!(e.suggestion().as_deref(), Some("atus"));
}

/// While the arrows walk the history the line is a past command, and
/// nothing is offered for it, though an older one goes on from it.
#[test]
fn nothing_is_offered_while_the_history_is_walked() {
    let mut e = with_commands(&["git status --short", "git status"]);
    e.history_prev();
    assert_eq!((e.buffer(), e.suggestion()), ("git status", None));
    assert!(!e.take_suggestion());
    assert_eq!(e.buffer(), "git status");
}

/// Nor while the history is searched: here nothing matched, so the
/// line is what was typed, and a command that starts with it is run
/// in another pane during the search.
#[test]
fn nothing_is_offered_while_the_history_is_searched() {
    let mut e = typed(&[], "make");
    e.search_start();
    e.history().append("make docs".into());
    assert_eq!((e.buffer(), e.suggestion()), ("make", None));
    e.cancel_history_recall();
    assert_eq!(e.suggestion().as_deref(), Some(" docs"));
}

/// Taking it is one undo step of its own, even one letter long after
/// a word typed letter by letter (a letter typed would join that
/// word's step).
#[test]
fn taking_it_is_one_undo_step() {
    let mut e = with_commands(&["git status"]);
    type_str(&mut e, "git statu");
    assert!(e.take_suggestion());
    assert_eq!((e.buffer(), e.cursor()), ("git status", 10));
    assert_eq!(e.suggestion(), None, "all of it was taken");
    assert!(e.undo());
    assert_eq!((e.buffer(), e.cursor()), ("git statu", 9));
    assert!(e.redo());
    assert_eq!(e.buffer(), "git status");
}

/// What each word taken adds to the line, until nothing is offered.
/// Each take adds something, and there are no more takes than
/// characters offered: a take that adds nothing, or one that never
/// runs out, fails here and does not loop for ever.
fn words_taken(e: &mut InputEditor) -> Vec<String> {
    let offered = e.suggestion().expect("something offered").chars().count();
    let mut words = Vec::new();
    for _ in 0..=offered {
        let before = e.buffer().len();
        if !e.take_suggested_word() {
            return words;
        }
        let word = e.buffer().get(before..).unwrap().to_string();
        assert!(!word.is_empty(), "a take added nothing after {words:?}");
        words.push(word);
    }
    panic!("more takes than the {offered} characters offered: {words:?}");
}

/// A word at a time: the blanks before a word go with it, a word
/// stops at a newline, and a newline is taken by itself. Each word is
/// an undo step.
#[test]
fn a_word_at_a_time_stops_at_each_newline() {
    let command = "for f in *.rs\ndo wc -l $f\ndone";
    let mut e = typed(&[command], "for f");
    assert_eq!(
        words_taken(&mut e),
        [
            " in", " *.rs", "\n", "do", " wc", " -l", " $f", "\n", "done"
        ]
    );
    assert_eq!(e.buffer(), command);
    assert!(e.undo());
    assert_eq!(e.buffer(), "for f in *.rs\ndo wc -l $f\n");
}

/// Blanks before a newline are a word of their own; a tab is a blank.
#[test]
fn blanks_before_a_newline_and_tabs() {
    let mut e = typed(&["ls  \n\tpwd -P"], "l");
    assert_eq!(words_taken(&mut e), ["s", "  ", "\n", "\tpwd", " -P"]);
}
