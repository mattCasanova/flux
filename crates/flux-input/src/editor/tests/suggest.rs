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

/// One of the ways to take what is offered.
type Take = fn(&mut InputEditor) -> bool;

/// A letter typed after a take is an undo step of its own, whether
/// the take was all of it or a word: one undo takes back the letter,
/// the next the take.
#[test]
fn a_letter_typed_after_a_take_is_its_own_undo_step() {
    let takes: [(Take, &str); 2] = [
        (InputEditor::take_suggestion, "git status --short"),
        (InputEditor::take_suggested_word, "git status"),
    ];
    for (take, taken) in takes {
        let mut e = typed(&["git status --short"], "git st");
        assert!(take(&mut e));
        type_str(&mut e, "x");
        assert_eq!(e.buffer(), format!("{taken}x"));
        assert!(e.undo());
        assert_eq!((e.buffer(), e.cursor()), (taken, taken.len()), "the letter");
        assert!(e.undo());
        assert_eq!((e.buffer(), e.cursor()), ("git st", 6), "the take");
    }
}

/// With an emoji and a CJK word in the command: what is offered goes
/// on from the last character typed, a word taken is the whole CJK
/// word, and the cursor ends after what was taken.
#[test]
fn text_beyond_ascii_is_offered_and_taken() {
    let command = "echo \u{1f680} \u{65e5}\u{672c}\u{8a9e} done";
    let mut e = typed(&[command], "echo \u{1f680}");
    let offered = " \u{65e5}\u{672c}\u{8a9e} done";
    assert_eq!(e.suggestion().as_deref(), Some(offered));
    assert!(e.take_suggested_word());
    let word = "echo \u{1f680} \u{65e5}\u{672c}\u{8a9e}";
    assert_eq!((e.buffer(), e.cursor()), (word, word.len()));
    assert_eq!(e.suggestion().as_deref(), Some(" done"));
    assert!(e.undo());
    assert!(e.take_suggestion());
    assert_eq!((e.buffer(), e.cursor()), (command, command.len()));
    let e = typed(&[command], "echo \u{1f680} \u{65e5}");
    let rest = "\u{672c}\u{8a9e} done";
    assert_eq!(e.suggestion().as_deref(), Some(rest), "inside the word");
}
