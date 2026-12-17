//! Tests of the editor: search and recall, lines, undo and redo.

fn with_commands(commands: &[&str]) -> InputEditor {
    let history = CommandHistory::in_memory(100);
    for command in commands {
        history.append(command.to_string());
    }
    InputEditor::with_history(history)
}

#[test]
fn searching_the_history_narrows_as_you_type() {
    let mut editor = with_commands(&[
        "git pull",
        "cargo build",
        "git push origin main",
        "ls",
        "git pull",
        "Cargo test",
    ]);
    editor.insert_str("draft");
    a_search_that_matches_nothing_keeps_the_words(&mut editor);
    typing_narrows_and_stepping_stops_at_the_oldest(&mut editor);
    words_match_in_any_order_and_any_case(&mut editor);
    esc_puts_the_draft_back(&mut editor);
    a_kept_command_is_in_the_buffer(&mut editor);
}

fn a_search_that_matches_nothing_keeps_the_words(editor: &mut InputEditor) {
    editor.search_start();
    assert_eq!(editor.search_query(), Some("draft"));
    assert!(editor.search_matches().is_empty());
    assert_eq!(editor.buffer(), "draft", "nothing matches: the words stay");
    for _ in 0..5 {
        editor.search_backspace();
    }
    // Everything, each command once, newest last.
    assert_eq!(editor.search_matches(), [1, 2, 3, 4, 5]);
    assert_eq!(editor.buffer(), "Cargo test", "the newest");
}

fn typing_narrows_and_stepping_stops_at_the_oldest(editor: &mut InputEditor) {
    editor.search_type("git");
    assert_eq!(editor.search_matches(), [2, 4]);
    assert_eq!(editor.buffer(), "git pull");
    editor.search_step(-1);
    assert_eq!(editor.buffer(), "git push origin main");
    editor.search_step(-1);
    assert_eq!(
        editor.buffer(),
        "git push origin main",
        "stops at the oldest"
    );
    editor.search_step(1);
    editor.search_step(1);
    assert_eq!(editor.buffer(), "git pull");
}

fn words_match_in_any_order_and_any_case(editor: &mut InputEditor) {
    editor.search_type(" MAIN");
    assert_eq!(editor.search_query(), Some("git MAIN"));
    assert_eq!(editor.search_matches(), [2]);
    editor.search_type(" pu");
    assert_eq!(editor.buffer(), "git push origin main");
    for _ in 0..12 {
        editor.search_backspace();
    }
    editor.search_type("carg");
    assert_eq!(editor.search_matches(), [1, 5], "any case");
}

fn esc_puts_the_draft_back(editor: &mut InputEditor) {
    editor.cancel_history_recall();
    assert_eq!(editor.buffer(), "draft");
    assert_eq!(editor.search_query(), None);
}

/// Kept: the command is in the buffer to edit or run.
fn a_kept_command_is_in_the_buffer(editor: &mut InputEditor) {
    editor.search_start();
    for _ in 0..5 {
        editor.search_backspace();
    }
    editor.search_type("build");
    assert!(editor.search_keep());
    assert!(!editor.search_keep(), "no search to keep from");
    assert_eq!(editor.buffer(), "cargo build");
    assert_eq!(editor.search_query(), None);
    assert_eq!(editor.take_line(), "cargo build");
}

/// A search begun while walking back keeps the draft that walk
/// saved, and starts with nothing typed.
#[test]
fn a_search_from_a_recall_keeps_the_draft() {
    let mut editor = with_commands(&["git pull", "ls"]);
    editor.insert_str("draft");
    editor.history_prev();
    assert_eq!(editor.buffer(), "ls");
    editor.search_start();
    assert_eq!(editor.search_query(), Some(""), "not the recalled line");
    editor.search_type("git");
    assert_eq!(editor.buffer(), "git pull");
    editor.cancel_history_recall();
    assert_eq!(editor.buffer(), "draft");
    assert!(!editor.is_in_history_recall());
}

/// Leaving a search that matched nothing puts back what was
/// being typed, not the words searched for.
#[test]
fn a_search_that_found_nothing_leaves_the_draft() {
    let mut editor = with_commands(&["git pull", "ls"]);
    editor.insert_str("dra");
    editor.search_start();
    editor.search_type("zzz");
    assert_eq!(editor.buffer(), "drazzz");
    assert!(!editor.search_keep(), "no command was kept");
    assert_eq!(editor.buffer(), "dra");
    assert_eq!(editor.search_query(), None);
    assert!(!editor.is_in_history_recall());
}

/// Text put into the box during a search (a paste from the
/// palette or the menu bar, which do not go through the keys)
/// ends the search with the command and the text both there.
#[test]
fn an_edit_during_a_search_ends_it_and_keeps_the_line() {
    let mut editor = with_commands(&["git pull", "ls"]);
    editor.insert_str("draft");
    editor.search_start();
    for _ in 0..5 {
        editor.search_backspace();
    }
    editor.search_type("git");
    assert_eq!(editor.buffer(), "git pull");
    editor.insert_str(" --rebase");
    assert_eq!(editor.search_query(), None);
    assert_eq!(editor.buffer(), "git pull --rebase");
    assert!(!editor.search_keep());
    assert_eq!(editor.buffer(), "git pull --rebase", "not wiped");
    assert_eq!(editor.take_line(), "git pull --rebase");
}

/// A pane walking back is not moved when the oldest commands are
/// dropped under it: a place is a command's for good.
#[test]
fn a_walk_is_not_moved_when_old_commands_are_dropped() {
    let history = CommandHistory::in_memory(3);
    for command in ["a", "b", "c"] {
        history.append(command.into());
    }
    let mut editor = InputEditor::with_history(history.clone());
    editor.history_prev();
    editor.history_prev();
    assert_eq!(editor.buffer(), "b");
    // Another pane runs two commands: `a` and `b` are dropped.
    history.append("d".into());
    history.append("e".into());
    editor.history_next();
    assert_eq!(editor.buffer(), "c", "the oldest kept: one press");
    editor.history_prev();
    assert_eq!(editor.buffer(), "c", "b is gone: c is the oldest");
    editor.history_next();
    editor.history_next();
    assert_eq!(editor.buffer(), "e");

    let mut editor = InputEditor::with_history(history.clone());
    editor.search_start();
    assert_eq!(editor.search_matches(), [2, 3, 4]);
    history.append("f".into());
    editor.search_step(-1);
    assert_eq!(editor.buffer(), "d", "the match before e");
    // `c` has been dropped: `d` is the oldest to stand on.
    editor.search_step(-1);
    assert_eq!(editor.buffer(), "d");
}

#[test]
fn a_command_taken_from_the_history_is_the_line_being_typed() {
    let mut editor = with_commands(&["git pull", "cargo build", "ls"]);
    editor.insert_str("draft");
    editor.search_start();
    assert!(editor.take_from_history(1));
    assert_eq!(editor.buffer(), "cargo build");
    assert_eq!(editor.cursor(), 11);
    assert_eq!(editor.search_query(), None);
    assert!(!editor.is_in_history_recall());
    assert!(!editor.take_from_history(99));
    assert_eq!(editor.buffer(), "cargo build");
    // It can be undone, back to what was being typed.
    editor.undo();
    editor.undo();
    assert_eq!(editor.buffer(), "draft");
}

/// Ctrl+C ends a recall or a search for good: nothing of it is
/// left for Esc or the arrows to bring back.
#[test]
fn clearing_the_line_ends_a_recall_and_a_search() {
    let mut editor = with_commands(&["git pull", "ls"]);
    editor.insert_str("draft");
    editor.history_prev();
    editor.clear();
    assert_eq!(editor.buffer(), "");
    assert!(!editor.is_in_history_recall());
    editor.cancel_history_recall();
    assert_eq!(editor.buffer(), "", "the old draft is gone");

    // A search with nothing typed and nothing in the box.
    let mut editor = InputEditor::new();
    editor.search_start();
    assert_eq!(editor.search_query(), Some(""));
    editor.clear();
    assert_eq!(editor.search_query(), None);

    let mut editor = with_commands(&["git pull", "ls"]);
    editor.search_start();
    assert_eq!(editor.buffer(), "ls");
    editor.clear();
    assert_eq!(editor.buffer(), "");
    assert_eq!(editor.search_query(), None);
    assert!(!editor.is_in_history_recall());
}

/// A recalled command that is then changed is a new command
/// being typed: the walk is over, and Up starts from the newest.
#[test]
fn changing_a_recalled_command_ends_the_recall() {
    let edits: [fn(&mut InputEditor); 5] = [
        |e| e.insert_str("x"),
        |e| e.backspace(),
        |e| {
            e.home();
            e.delete_forward();
        },
        |e| e.replace_range(0, 1, "z"),
        |e| {
            e.undo();
        },
    ];
    for edit in edits {
        let mut editor = with_commands(&["git pull", "cargo build", "ls"]);
        editor.history_prev();
        editor.history_prev();
        assert_eq!(editor.history_cursor(), Some(1));
        edit(&mut editor);
        assert_eq!(editor.history_cursor(), None);
        editor.history_prev();
        assert_eq!(editor.buffer(), "ls");
    }
    // Moving the cursor changes nothing.
    let mut editor = with_commands(&["git pull", "ls"]);
    editor.history_prev();
    editor.move_left();
    editor.home();
    assert!(editor.is_in_history_recall());
}

use super::*;

mod moves;
mod recall;
mod suggest;

#[test]
fn line_count_single_line() {
    let e = InputEditor::new();
    assert_eq!(e.line_count(), 1);
}

#[test]
fn line_count_three_lines() {
    let mut e = InputEditor::new();
    e.insert_str("a\nb\nc");
    assert_eq!(e.line_count(), 3);
}

#[test]
fn cursor_line_tracks_newlines() {
    let mut e = InputEditor::new();
    e.insert_str("foo\nbar\nbaz");
    // Cursor at end of buffer, which is line 2
    assert_eq!(e.cursor_line(), 2);
    e.home();
    assert_eq!(e.cursor_line(), 0);
}

#[test]
fn move_up_preserves_column() {
    let mut e = InputEditor::new();
    e.insert_str("hello\nworld");
    // Cursor at end of "world" — col 5, line 1
    assert_eq!(e.cursor_line(), 1);
    assert_eq!(e.cursor_col_in_line(), 5);
    assert!(e.move_up());
    assert_eq!(e.cursor_line(), 0);
    assert_eq!(e.cursor_col_in_line(), 5);
}

#[test]
fn move_up_clamps_to_shorter_line() {
    let mut e = InputEditor::new();
    e.insert_str("hi\nworld");
    // Cursor at end of "world" — col 5, line 1
    assert!(e.move_up());
    // "hi" is only 2 chars, so cursor clamps to end of "hi"
    assert_eq!(e.cursor_line(), 0);
    assert_eq!(e.cursor_col_in_line(), 2);
}

#[test]
fn move_up_returns_false_on_first_line() {
    let mut e = InputEditor::new();
    e.insert_str("hello");
    assert!(!e.move_up());
}

#[test]
fn move_down_preserves_column_and_reports_false_at_end() {
    let mut e = InputEditor::new();
    e.insert_str("foo\nbar\nbaz");
    e.home(); // back to (0, 0)
    assert!(e.move_down());
    assert_eq!(e.cursor_line(), 1);
    assert_eq!(e.cursor_col_in_line(), 0);
    assert!(e.move_down());
    assert_eq!(e.cursor_line(), 2);
    // Last line — can't go further
    assert!(!e.move_down());
}

#[test]
fn home_line_and_end_line_in_middle_of_multi_line() {
    let mut e = InputEditor::new();
    e.insert_str("first\nsecond\nthird");
    // Cursor at end of "third" (col 5). Move up preserves column,
    // so we land at col 5 inside "second" (which is 6 chars long
    // and easily accommodates col 5).
    e.move_up();
    assert_eq!(e.cursor_line(), 1);
    assert_eq!(e.cursor_col_in_line(), 5);
    // home_line jumps to the start of "second"
    e.home_line();
    assert_eq!(e.cursor_col_in_line(), 0);
    // end_line jumps to the end of "second" (col 6)
    e.end_line();
    assert_eq!(e.cursor_col_in_line(), 6);
}

#[test]
fn insert_newline_splits_buffer() {
    let mut e = InputEditor::new();
    e.insert_str("hello");
    e.insert_newline();
    e.insert_str("world");
    assert_eq!(e.line_count(), 2);
    assert_eq!(e.buffer(), "hello\nworld");
}

// ---- undo / redo (F17) ----

fn type_str(e: &mut InputEditor, text: &str) {
    for ch in text.chars() {
        e.insert_str(&ch.to_string());
    }
}

#[test]
fn typing_coalesces_by_word_and_undo_redo_round_trips() {
    let mut e = InputEditor::new();
    type_str(&mut e, "git commit");
    assert_eq!(e.buffer(), "git commit");
    assert!(e.undo());
    assert_eq!(e.buffer(), "git ", "one word (and its space) per step");
    assert_eq!(e.cursor(), 4);
    assert!(e.undo());
    assert_eq!(e.buffer(), "");
    assert!(!e.undo(), "nothing left");
    assert!(e.redo());
    assert_eq!(e.buffer(), "git ");
    assert!(e.redo());
    assert_eq!(e.buffer(), "git commit");
    assert!(!e.redo());
}

#[test]
fn backspaces_coalesce_and_new_edit_clears_redo() {
    let mut e = InputEditor::new();
    type_str(&mut e, "hello");
    e.backspace();
    e.backspace();
    assert_eq!(e.buffer(), "hel");
    assert!(e.undo());
    assert_eq!(e.buffer(), "hello", "both backspaces undone together");
    assert!(e.undo());
    assert_eq!(e.buffer(), "");
    assert!(e.redo());
    assert_eq!(e.buffer(), "hello");
    type_str(&mut e, "!");
    assert!(!e.redo(), "a fresh edit clears the redo stack");
    assert_eq!(e.buffer(), "hello!");
}

#[test]
fn movement_splits_groups_and_paste_clear_are_own_steps() {
    let mut e = InputEditor::new();
    type_str(&mut e, "ab");
    e.move_left();
    type_str(&mut e, "X");
    assert_eq!(e.buffer(), "aXb");
    assert!(e.undo());
    assert_eq!(e.buffer(), "ab", "typing after a move is its own group");
    e.end();
    e.insert_str(" && make"); // paste: multi-char
    assert_eq!(e.buffer(), "ab && make");
    e.clear();
    assert_eq!(e.buffer(), "");
    assert!(e.undo());
    assert_eq!(e.buffer(), "ab && make", "clear is undoable");
    assert!(e.undo());
    assert_eq!(e.buffer(), "ab", "paste is one step");
}

#[test]
fn take_line_resets_undo_history() {
    let mut e = InputEditor::new();
    type_str(&mut e, "ls");
    drop(e.take_line());
    assert!(!e.undo());
    assert_eq!(e.buffer(), "");
}

/// A range that cuts a character in two, runs past the end or
/// runs backwards changes nothing (it used to panic).
#[test]
fn replacing_what_is_not_a_piece_of_the_line_changes_nothing() {
    let mut e = InputEditor::new();
    e.insert_str("caf\u{e9} x");
    for (start, end) in [(4, 5), (0, 4), (2, 99), (5, 2)] {
        e.replace_range(start, end, "!");
        assert_eq!(e.buffer(), "caf\u{e9} x", "{start}..{end}");
        assert_eq!(e.cursor(), 7);
    }
    e.replace_range(3, 5, "e");
    assert_eq!(e.buffer(), "cafe x");
    assert_eq!(e.cursor(), 4);
}

/// A cursor inside a character cannot come about; were it to,
/// every reading and edit treats it as the end of the line.
#[test]
fn a_cursor_inside_a_character_is_taken_as_the_end() {
    let mut e = InputEditor::new();
    e.insert_str("a\nh\u{e9}");
    e.cursor = 4; // inside the two-byte `é`
    assert_eq!(e.cursor_col(), 4);
    assert_eq!(e.cursor_line(), 1);
    assert_eq!(e.cursor_col_in_line(), 2);
    e.insert_str("!");
    assert_eq!(e.buffer(), "a\nh\u{e9}!");
    e.cursor = 4;
    e.backspace();
    assert_eq!(e.buffer(), "a\nh\u{e9}");
    e.cursor = 4;
    e.move_left();
    assert_eq!(e.cursor(), 3);
    e.cursor = 4;
    assert!(e.move_up());
    assert_eq!(e.cursor(), 1);
    e.cursor = 4;
    e.end_line();
    assert_eq!(e.cursor(), 5);
}
