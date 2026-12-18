//! Branches on offer: which words want them, how the word filters
//! them, and how a name taken is written.

use super::*;

/// Three branches as the app hands them over: newest first, `main`
/// checked out.
fn three() -> Vec<(String, bool)> {
    [("main", true), ("feat/x", false), ("fix/y", false)]
        .map(|(name, current)| (name.to_owned(), current))
        .to_vec()
}

/// The menu for `line`, the cursor at its end, offered [`three`].
fn offered(line: &str) -> Autocomplete {
    let token = Autocomplete::should_trigger(line, line.len()).unwrap();
    assert_eq!(token.wants(), Wants::Branches, "{line}");
    let mut menu = Autocomplete::default();
    menu.offer_branches(&token, three());
    menu
}

fn names(menu: &Autocomplete) -> Vec<&str> {
    menu.visible_candidates()
        .iter()
        .map(|cand| cand.name.as_str())
        .collect()
}

/// The first word after `git checkout` or `git switch` wants a
/// branch, after a wrapper too; a word after an option or after the
/// branch, or after another command, does not.
#[test]
fn the_first_word_after_git_checkout_or_switch_wants_a_branch() {
    let cases = [
        ("git checkout ", Wants::Branches),
        ("git switch fe", Wants::Branches),
        ("sudo git checkout ", Wants::Branches),
        ("git checkout -b ", Wants::Paths),
        ("git checkout main -- ", Wants::Paths),
        ("git add ", Wants::Paths),
        ("ls ", Wants::Paths),
        ("cd ", Wants::Folders),
    ];
    for (line, wants) in cases {
        let token = Autocomplete::should_trigger(line, line.len()).unwrap();
        assert_eq!(token.wants(), wants, "{line}");
    }
}

/// Each branch in the order given, the one checked out marked; the
/// word typed, whole, filters them, a slash in it too; one taken
/// replaces the word.
#[test]
fn the_word_whole_filters_the_branches() {
    let mut menu = offered("git checkout ");
    assert_eq!(names(&menu), ["main", "feat/x", "fix/y"]);
    let marked = menu.visible_candidates()[0].kind;
    assert_eq!(marked, CandidateKind::Branch { current: true });
    assert!(menu.update_filter("git checkout f", 14));
    assert_eq!(names(&menu), ["feat/x", "fix/y"]);
    assert!(menu.update_filter("git checkout feat/", 18));
    assert_eq!(names(&menu), ["feat/x"]);
    assert_eq!(menu.selected_path(), None, "a branch is not on disk");
    assert_eq!(
        menu.commit("git checkout feat/", 18),
        Some((13..18, "feat/x".to_owned()))
    );
    assert!(!menu.update_filter("git checkout feat/q", 19));
    assert!(!menu.active(), "no branch starts so");
}

/// A name is written as the shell must read it: in the quote open at
/// the cursor, or escaped.
#[test]
fn a_branch_taken_is_written_for_the_shell() {
    let menu = offered("git checkout 'fe");
    assert_eq!(
        menu.commit("git checkout 'fe", 16),
        Some((13..16, "'feat/x'".to_owned()))
    );
    let token = Autocomplete::should_trigger("git switch ", 11).unwrap();
    let mut menu = Autocomplete::default();
    menu.offer_branches(&token, [("a&b".to_owned(), false)]);
    assert_eq!(
        menu.commit("git switch ", 11),
        Some((11..11, "a\\&b".to_owned()))
    );
}

/// A word with a variable in it names no branch: nothing is offered.
/// Backing out of the word closes the menu.
#[test]
fn a_word_that_is_not_a_name_closes_the_menu() {
    let menu = offered("git checkout $B");
    assert!(!menu.active());
    let mut menu = offered("git checkout m");
    assert_eq!(names(&menu), ["main"]);
    assert!(!menu.update_filter("git checkout", 12));
    assert!(!menu.active());
}
