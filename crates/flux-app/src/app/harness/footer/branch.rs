//! A press on the strip's branch: the repository's branches offered
//! in the completion menu, newest first; a pick puts `git checkout`
//! and the branch on the line, and Enter runs it. Tab after `git
//! checkout ` offers the same.

use flux_renderer::ChipKind;
use winit::keyboard::NamedKey;

use crate::app::PopupState;

use super::super::fake_git::{FakeGit, TWO_FILES};
use super::super::test_app::TestApp;
use super::chips::{on_chip, strip_in};

/// An app with the strip, its shell in a repository on `main` with a
/// newer branch `feat/x` and an older `fix/y`, as git lists them.
fn with_branches(fake: &FakeGit) -> Option<TestApp> {
    let a = fake.repository("a", TWO_FILES);
    fake.branches(
        &a,
        &[
            ("feat/x", false, 1_800_000_000, "add the x"),
            ("main", true, 1_790_000_000, "start"),
            ("fix/y", false, 1_780_000_000, "mend the y"),
        ],
    );
    strip_in(fake, &a)
}

/// The rows of the completion menu, in order.
fn rows(t: &TestApp) -> Vec<String> {
    t.app
        .typing
        .autocomplete
        .visible_candidates()
        .iter()
        .map(|cand| cand.name.clone())
        .collect()
}

fn menu_is_up(t: &TestApp) -> bool {
    matches!(t.app.overlays.popup, PopupState::Autocomplete)
}

fn press_branch(t: &mut TestApp) {
    let (x, y) = on_chip(t, ChipKind::Branch);
    t.click(x, y);
}

/// The press offers every branch in git's order, newest first; a pick
/// fills the line and runs nothing; Enter runs it.
#[test]
fn a_press_on_the_branch_offers_the_branches_and_a_pick_fills_the_line() {
    let fake = FakeGit::new("branch-pick");
    let Some(mut t) = with_branches(&fake) else {
        return;
    };
    let before = t.written(0);
    press_branch(&mut t);
    assert!(menu_is_up(&t), "the menu is up");
    assert_eq!(t.input(), "git checkout ");
    assert_eq!(rows(&t), ["feat/x", "main", "fix/y"]);
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::Enter);
    assert!(!menu_is_up(&t));
    assert_eq!(t.input(), "git checkout fix/y");
    assert_eq!(t.written(0), before, "a pick runs nothing");
    t.key(NamedKey::Enter);
    assert_eq!(t.written(0), format!("{before}git checkout fix/y\r"));
}

/// Escape takes away the line the press typed, and runs nothing.
#[test]
fn escape_takes_the_checkout_away() {
    let fake = FakeGit::new("branch-escape");
    let Some(mut t) = with_branches(&fake) else {
        return;
    };
    let before = t.written(0);
    press_branch(&mut t);
    t.key(NamedKey::Escape);
    assert!(!menu_is_up(&t));
    assert_eq!(t.input(), "");
    assert_eq!(t.written(0), before);
}

/// The card beside the menu says what git listed of the branch stood
/// on: whether it is checked out, its last commit's subject and age.
#[test]
fn the_card_tells_the_branch_stood_on() {
    let fake = FakeGit::new("branch-card");
    let Some(mut t) = with_branches(&fake) else {
        return;
    };
    press_branch(&mut t);
    t.key(NamedKey::ArrowDown);
    let card = t.app.detail_of_picked().unwrap();
    assert_eq!(card.path, "main");
    assert_eq!(card.facts[..2], ["Branch · checked out", "start"]);
    assert!(card.facts[2].starts_with("Committed "), "{:?}", card.facts);
}

/// Tab after `git checkout` and part of a name offers the branches it
/// starts, a slash in it too; one alone is taken at once.
#[test]
fn tab_after_git_checkout_offers_the_branches() {
    let fake = FakeGit::new("branch-tab");
    let Some(mut t) = with_branches(&fake) else {
        return;
    };
    t.type_text("git checkout f");
    t.key(NamedKey::Tab);
    assert!(menu_is_up(&t));
    assert_eq!(rows(&t), ["feat/x", "fix/y"]);
    t.key(NamedKey::Escape);
    t.type_text("eat/");
    t.key(NamedKey::Tab);
    assert!(!menu_is_up(&t), "one branch is taken, not offered");
    assert_eq!(t.input(), "git checkout feat/x");
}
