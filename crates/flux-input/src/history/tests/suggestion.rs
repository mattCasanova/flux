//! The rest of a past command offered for what is typed: the newest
//! command that starts with it, read from the start, case counted.

use super::*;

/// A history of `commands`, oldest first.
fn of(commands: &[&str]) -> CommandHistory {
    let history = CommandHistory::in_memory(100);
    for command in commands {
        history.append((*command).to_string());
    }
    history
}

/// Of two commands that start with what is typed, the newer is
/// offered, whichever is longer.
#[test]
fn the_newest_command_that_starts_with_it_is_offered() {
    let history = of(&["git status --short", "git stash", "ls"]);
    assert_eq!(history.suggestion_for("git st").as_deref(), Some("ash"));
    assert_eq!(
        history.suggestion_for("git stat").as_deref(),
        Some("us --short")
    );
    assert_eq!(history.suggestion_for("l").as_deref(), Some("s"));
}

/// The command must start with the whole of what is typed, in the
/// same case: `Git` is not `git`, and a word found further in (what
/// a search of the history finds) is not a start.
#[test]
fn it_reads_from_the_start_and_case_counts() {
    let history = of(&["git status"]);
    assert_eq!(history.suggestion_for("Git"), None);
    assert_eq!(history.suggestion_for("status"), None);
    assert_eq!(history.suggestion_for("git  "), None);
    assert_eq!(history.suggestion_for("g").as_deref(), Some("it status"));
}

/// Nothing typed is offered nothing, though every command starts
/// with it; and a command no longer than what is typed has no rest.
#[test]
fn nothing_typed_and_the_same_command_are_offered_nothing() {
    let history = of(&["git status"]);
    assert_eq!(history.suggestion_for(""), None);
    assert_eq!(history.suggestion_for("git status"), None);
    assert_eq!(of(&[]).suggestion_for("git"), None);
}

/// A command whose rest would start with a character of no width
/// goes on from inside the last character typed, not after it: a
/// combining accent, a joiner, a variation selector. It is passed
/// over for an older command that goes on from a whole character.
#[test]
fn a_rest_that_starts_inside_a_character_is_passed_over() {
    let cases = [
        ("cafe", "cafe\u{301} noir"),
        ("echo \u{1f468}", "echo \u{1f468}\u{200d}\u{1f469}"),
        ("echo \u{2764}", "echo \u{2764}\u{fe0f}"),
    ];
    for (typed, joined) in cases {
        let older = format!("{typed} plain");
        assert_eq!(of(&[joined]).suggestion_for(typed), None, "{joined:?}");
        let history = of(&[&older, joined]);
        assert_eq!(
            history.suggestion_for(typed).as_deref(),
            Some(" plain"),
            "{joined:?}"
        );
    }
}

/// A rest that starts with a wide character is offered: the
/// character is whole, two cells wide.
#[test]
fn a_rest_that_starts_with_a_wide_character_is_offered() {
    let history = of(&["echo \u{65e5}\u{672c}\u{8a9e}"]);
    assert_eq!(
        history.suggestion_for("echo ").as_deref(),
        Some("\u{65e5}\u{672c}\u{8a9e}")
    );
    assert_eq!(
        history.suggestion_for("echo \u{65e5}").as_deref(),
        Some("\u{672c}\u{8a9e}")
    );
}

/// A newer command that is the same as what is typed is passed over
/// for an older one that goes on: only a longer command has a rest.
#[test]
fn a_command_the_same_as_the_line_is_passed_over() {
    let history = of(&["git status --short", "git status"]);
    assert_eq!(
        history.suggestion_for("git status").as_deref(),
        Some(" --short")
    );
}
