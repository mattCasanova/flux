//! Tests of the chosen row: how it moves, where it stops, and how
//! typing on narrows what is offered.

use log::Level;

use super::*;
use flux_testlog::{at, logged};

/// A popup open on a folder holding the files `names`, after `ls `.
fn open_on(names: &[&str]) -> (tempfile::TempDir, Autocomplete) {
    let dir = tempfile::tempdir().unwrap();
    for name in names {
        fs::write(dir.path().join(name), "").unwrap();
    }
    let mut ac = Autocomplete::default();
    ac.trigger(Some(dir.path()), &token("ls ", 3, 3, "ls"))
        .unwrap();
    (dir, ac)
}

/// Fourteen names, in the order they are listed.
fn fourteen() -> Vec<String> {
    (b'a'..=b'n').map(|c| char::from(c).to_string()).collect()
}

type Step = fn(&mut Autocomplete);

/// Take each step in turn; the chosen row after it must be the one
/// written next to it.
fn walk(ac: &mut Autocomplete, steps: &[(Step, usize)]) {
    for (n, (step, wanted)) in steps.iter().enumerate() {
        step(ac);
        assert_eq!(ac.selected_index(), *wanted, "after step {n}");
    }
}

#[test]
fn the_choice_moves_a_row_and_stops_at_the_ends() {
    let (_dir, mut ac) = open_on(&["a", "b", "c"]);
    let next: Step = Autocomplete::select_next;
    let prev: Step = Autocomplete::select_prev;
    assert_eq!(ac.selected_index(), 0, "it opens on the first row");
    walk(
        &mut ac,
        &[
            (prev, 0),
            (next, 1),
            (next, 2),
            (next, 2),
            (prev, 1),
            (prev, 0),
        ],
    );
}

#[test]
fn cycling_wraps_around_both_ends() {
    let (_dir, mut ac) = open_on(&["a", "b", "c"]);
    let next: Step = Autocomplete::cycle_next;
    let prev: Step = Autocomplete::cycle_prev;
    walk(
        &mut ac,
        &[
            (next, 1),
            (next, 2),
            (next, 0),
            (prev, 2),
            (prev, 1),
            (prev, 0),
        ],
    );
}

/// With more entries than a menu has rows, the choice goes on to
/// the last of them: the cap of twelve it used to stop at left the
/// rest out of reach.
#[test]
fn the_choice_goes_past_the_twelfth_entry() {
    let names = fourteen();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (_dir, mut ac) = open_on(&names);
    assert_eq!(ac.visible_candidates().len(), 14);
    for _ in 0..20 {
        ac.select_next();
    }
    assert_eq!(ac.selected_index(), 13, "stops at the last");
    let next: Step = Autocomplete::cycle_next;
    let prev: Step = Autocomplete::cycle_prev;
    walk(&mut ac, &[(next, 0), (prev, 13), (prev, 12)]);
    assert!(!ac.select(14), "there is no fifteenth");
    assert_eq!(ac.selected_index(), 12);
}

/// A closed popup has no rows to move among; one that is open with
/// nothing in it (which `trigger` never leaves) does not move either.
#[test]
fn a_closed_or_empty_popup_does_not_move() {
    let steps: [Step; 4] = [
        Autocomplete::select_next,
        Autocomplete::select_prev,
        Autocomplete::cycle_next,
        Autocomplete::cycle_prev,
    ];
    let (_dir, mut closed) = open_on(&["a", "b", "c"]);
    assert!(closed.select(1));
    closed.active = false;
    let mut empty = Autocomplete {
        active: true,
        ..Autocomplete::default()
    };
    for (n, step) in steps.iter().enumerate() {
        step(&mut closed);
        step(&mut empty);
        assert_eq!(
            (closed.selected_index(), empty.selected_index()),
            (1, 0),
            "step {n}"
        );
    }
}

#[test]
fn the_popup_says_where_its_word_starts_and_what_is_chosen() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["a", "b", "c"] {
        fs::write(dir.path().join(name), "").unwrap();
    }
    let mut ac = Autocomplete::default();
    assert_eq!((ac.token_start(), ac.visible_len()), (0, 0));
    ac.trigger(Some(dir.path()), &token("ls -l ", 6, 6, "ls"))
        .unwrap();
    assert_eq!(
        (ac.token_start(), ac.selected_index(), ac.visible_len()),
        (6, 0, 3)
    );
    assert!(ac.select(2));
    assert_eq!(ac.selected_index(), 2);
    assert_eq!(ac.commit("ls -l ", 6), Some((6..6, "c".to_string())));
}

/// When typing leaves fewer rows than the one chosen, the choice
/// goes to the last row left; a row still there is kept.
#[test]
fn narrowing_keeps_the_choice_on_a_row_that_is_shown() {
    let (_dir, mut ac) = open_on(&["alpha", "alps", "beta"]);
    // (row chosen first, the line typed, row chosen after, rows left)
    let cases = [
        (2, "ls al", 1, 2),
        (0, "ls al", 0, 2),
        (1, "ls alp", 1, 2),
        (1, "ls alph", 0, 1),
        (0, "ls ", 0, 3),
    ];
    for (before, line, after, left) in cases {
        assert!(ac.select(before), "{line:?}");
        assert!(ac.update_filter(line, line.len()), "{line:?}");
        assert_eq!(
            (ac.selected_index(), ac.visible_len()),
            (after, left),
            "{line:?} from row {before}"
        );
    }
}

/// Typing what matches nothing closes the popup; so does going back
/// past where the word starts, which is no fault and is not logged
/// as one.
#[test]
fn the_popup_closes_when_nothing_matches_or_the_word_is_left() {
    let (_dir, mut ac) = open_on(&["alpha", "alps", "beta"]);
    assert!(!ac.update_filter("ls zz", 5));
    assert!(!ac.active());

    let (_dir, mut ac) = open_on(&["alpha", "alps", "beta"]);
    let (kept, log) = logged(|| ac.update_filter("ls", 2));
    assert!(!kept);
    assert!(!ac.active());
    assert_eq!(at(&log, Level::Error), [""; 0]);
    assert!(!ac.update_filter("ls a", 4), "closed: it stays closed");
}

/// On a later line of a command of several lines, the command is the
/// first word of that line.
#[test]
fn a_word_on_a_later_line_is_completed_after_that_line_s_command() {
    let buffer = "echo hi\ncd s";
    assert_eq!(
        Autocomplete::should_trigger(buffer, 12),
        Some(token(buffer, 12, 11, "cd"))
    );
    assert_eq!(Autocomplete::should_trigger(buffer, 10), None);
    assert_eq!(
        Autocomplete::should_trigger("ls x\necho s", 11),
        Some(token("ls x\necho s", 11, 10, "echo"))
    );
}

/// `~` alone is the home folder: Tab gives it its slash, and after
/// the slash the home folder's entries are offered.
#[test]
fn a_tilde_alone_is_the_home_folder() {
    let home = dirs::home_dir().expect("the tests run as a user with a home folder");
    let mut ac = Autocomplete::default();
    ac.trigger(Some(Path::new("/")), &token("ls ~", 4, 3, "ls"))
        .unwrap();
    assert_eq!(ac.selected_path(), Some((home.clone(), "~/".to_string())));
    assert_eq!(ac.commit("ls ~", 4), Some((3..4, "~/".to_string())));
    ac.trigger(Some(Path::new("/")), &token("ls ~/", 5, 3, "ls"))
        .unwrap();
    assert_eq!(ac.listed(), home);
    assert_eq!(ac.raw_dir_token, "~/");
}
