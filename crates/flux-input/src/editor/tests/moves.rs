//! Tests of stepping: the cursor along the line and down a line, a
//! search through its matches; of deleting at the cursor, and of what
//! a paste is to undo.

use super::*;

/// Right goes one character at a time, whatever its width in bytes,
/// and stops at the end.
#[test]
fn the_cursor_steps_right_a_character_at_a_time() {
    let mut e = InputEditor::new();
    e.insert_str("a\u{e9}\u{3000}b");
    e.home();
    for (wanted, column) in [(1, 1), (3, 2), (6, 3), (7, 4), (7, 4)] {
        e.move_right();
        assert_eq!((e.cursor(), e.cursor_col()), (wanted, column));
    }
}

#[test]
fn deleting_forward_takes_the_whole_character_at_the_cursor() {
    let mut e = InputEditor::new();
    e.insert_str("a\u{e9}b");
    e.home();
    e.move_right();
    e.delete_forward();
    assert_eq!((e.buffer(), e.cursor()), ("ab", 1));
    e.delete_forward();
    assert_eq!((e.buffer(), e.cursor()), ("a", 1));
    e.delete_forward();
    assert_eq!((e.buffer(), e.cursor()), ("a", 1), "nothing is after it");
}

/// Stepping right ends the word being typed, as any move does.
#[test]
fn typing_after_a_step_right_is_its_own_undo_step() {
    let mut e = InputEditor::new();
    for ch in ["a", "b"] {
        e.insert_str(ch);
    }
    e.move_right();
    e.insert_str("c");
    assert!(e.undo());
    assert_eq!(e.buffer(), "ab");
}

/// A paste does not join the word typed before it, and what is typed
/// after does not join the paste.
#[test]
fn a_paste_is_its_own_undo_step_with_no_move_around_it() {
    let mut e = InputEditor::new();
    e.insert_str("a");
    e.insert_str("b");
    e.insert_str("cd");
    e.insert_str("e");
    for wanted in ["abcd", "ab", ""] {
        assert!(e.undo());
        assert_eq!(e.buffer(), wanted);
    }
    assert!(!e.undo());
}

/// Down keeps the column, on a line that does not start the buffer
/// too; a shorter line below takes the cursor to its end.
#[test]
fn moving_down_keeps_the_column_where_the_line_below_has_it() {
    let mut e = InputEditor::new();
    e.insert_str("abcd\nxyzw\nq");
    e.home();
    e.move_right();
    e.move_right();
    for (moved, cursor, line, column) in [(true, 7, 1, 2), (true, 11, 2, 1), (false, 11, 2, 1)] {
        assert_eq!(e.move_down(), moved);
        assert_eq!(
            (e.cursor(), e.cursor_line(), e.cursor_col_in_line()),
            (cursor, line, column)
        );
    }
}

/// A search steps through its matches by as many as it is told, and
/// stops on the oldest and the newest.
#[test]
fn a_search_steps_by_as_many_matches_as_asked_and_stops_at_the_ends() {
    let mut e = with_commands(&["git a", "ls", "git b", "git c", "git d"]);
    e.insert_str("git");
    e.search_start();
    assert_eq!(e.buffer(), "git d", "the newest first");
    for (by, wanted) in [
        (-1, "git c"),
        (-1, "git b"),
        (0, "git b"),
        (5, "git d"),
        (1, "git d"),
        (-2, "git b"),
        (-5, "git a"),
        (2, "git c"),
    ] {
        e.search_step(by);
        assert_eq!(e.buffer(), wanted, "after a step of {by}");
    }
}

/// Up and down keep the cursor in its cell, not at its count of
/// characters: a wide character is two cells. (The count was kept,
/// so the cursor went sideways between a line of wide characters
/// and a line of plain ones.) A cell in the middle of a wide
/// character is the place before it, and a cell past the end of a
/// line is its end.
#[test]
fn up_and_down_keep_the_cell_across_wide_characters() {
    enum Step {
        Left,
        Up,
        Down,
        Type(&'static str),
    }
    use Step::{Down, Left, Type, Up};
    let wide = "\u{65e5}\u{672c}\u{8a9e}x";
    let mut e = InputEditor::new();
    e.insert_str(&format!("{wide}\nabcdef"));
    // Each step, and the text before the cursor on its line after.
    let steps = [
        (Left, "abcde"),
        (Left, "abcd"),
        // Cell 4 is after two wide characters.
        (Up, "\u{65e5}\u{672c}"),
        (Down, "abcd"),
        // Cell 3 is the middle of the second wide character.
        (Left, "abc"),
        (Up, "\u{65e5}"),
        (Down, "ab"),
        // Cell 8 is past the end of the line above, which has 7.
        (Type("cdef!!"), "abcdef!!"),
        (Up, wide),
        (Down, "abcdef!"),
    ];
    for (at, (step, want)) in steps.into_iter().enumerate() {
        let moved = match step {
            Left => {
                e.move_left();
                true
            }
            Up => e.move_up(),
            Down => e.move_down(),
            Type(text) => {
                e.insert_str(text);
                true
            }
        };
        assert!(moved, "step {at} moves");
        let upto = e.buffer().get(..e.cursor()).unwrap();
        let before = upto.rsplit('\n').next().unwrap();
        assert_eq!(before, want, "after step {at}");
    }
    assert!(!e.move_down(), "the last line");
}
