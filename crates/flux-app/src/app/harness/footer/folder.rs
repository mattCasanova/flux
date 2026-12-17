//! A press on the strip's folder: the folders under the shell's own
//! offered in the completion menu, and a pick `cd`s there.

use std::path::Path;

use flux_renderer::ChipKind;
use winit::keyboard::NamedKey;

use crate::app::PopupState;

use super::super::fake_git::{FakeGit, TWO_FILES};
use super::super::test_app::{RUNNING, TestApp};
use super::chips::{on_chip, strip_in};

/// An app with the strip, its shell in a repository holding the
/// folders `names`, hidden ones not offered.
fn in_folders(fake: &FakeGit, names: &[&str]) -> Option<(TestApp, std::path::PathBuf)> {
    let a = fake.repository("a", TWO_FILES);
    for name in names {
        std::fs::create_dir_all(a.join(name)).unwrap();
    }
    let mut t = strip_in(fake, &a)?;
    t.app.prefs.config.completion.show_hidden = false;
    Some((t, a))
}

/// A press on the folder chip.
fn press_folder(t: &mut TestApp) {
    let (x, y) = on_chip(t, ChipKind::Folder);
    t.click(x, y);
}

fn menu_is_up(t: &TestApp) -> bool {
    matches!(t.app.overlays.popup, PopupState::Autocomplete)
}

/// What the shell was sent after `before`.
fn sent_since(t: &TestApp, before: &str) -> String {
    let all = t.written(0);
    let Some(since) = all.strip_prefix(before) else {
        panic!("what the shell was sent before is gone: {all:?}");
    };
    since.to_owned()
}

#[test]
fn a_press_on_the_folder_offers_its_folders_and_a_pick_cds_there() {
    let fake = FakeGit::new("folder-pick");
    let Some((mut t, _)) = in_folders(&fake, &["alpha", "beta"]) else {
        return;
    };
    let before = t.written(0);
    press_folder(&mut t);
    assert!(menu_is_up(&t), "the menu is up");
    assert_eq!(t.input(), "cd ");
    assert_eq!(sent_since(&t, &before), "", "nothing runs on the press");
    t.key(NamedKey::ArrowDown);
    t.key(NamedKey::Enter);
    assert!(!menu_is_up(&t));
    assert_eq!(sent_since(&t, &before), "cd beta/\r", "the pick ran");
    assert_eq!(t.input(), "");
}

#[test]
fn a_single_folder_is_offered_not_taken() {
    let fake = FakeGit::new("folder-one");
    let Some((mut t, _)) = in_folders(&fake, &["only"]) else {
        return;
    };
    let before = t.written(0);
    press_folder(&mut t);
    assert!(menu_is_up(&t), "a press is not a pick");
    assert_eq!(sent_since(&t, &before), "");
}

#[test]
fn escape_takes_the_cd_away_and_runs_nothing() {
    let fake = FakeGit::new("folder-escape");
    let Some((mut t, _)) = in_folders(&fake, &["alpha", "beta"]) else {
        return;
    };
    let before = t.written(0);
    press_folder(&mut t);
    t.key(NamedKey::Escape);
    assert!(!menu_is_up(&t));
    assert_eq!(t.input(), "", "the cd is gone");
    assert_eq!(sent_since(&t, &before), "");
    t.type_text("ls ");
    t.key(NamedKey::Tab);
    t.key(NamedKey::Enter);
    assert_eq!(t.input(), "ls alpha/", "a pick from Tab after it fills in");
    assert_eq!(sent_since(&t, &before), "", "and runs nothing");
}

#[test]
fn words_on_the_line_are_kept_and_nothing_is_offered() {
    let fake = FakeGit::new("folder-words");
    let Some((mut t, _)) = in_folders(&fake, &["alpha", "beta"]) else {
        return;
    };
    t.type_text("echo hi");
    press_folder(&mut t);
    assert!(!menu_is_up(&t));
    assert_eq!(t.input(), "echo hi");
    assert!(t.notice_text().contains("clear it"), "{}", t.notice_text());
}

#[test]
fn while_a_program_runs_nothing_is_offered() {
    let fake = FakeGit::new("folder-running");
    let Some((mut t, _)) = in_folders(&fake, &["alpha", "beta"]) else {
        return;
    };
    t.feed(0, RUNNING);
    let before = t.written(0);
    press_folder(&mut t);
    assert!(!menu_is_up(&t));
    assert_eq!(sent_since(&t, &before), "", "the program heard nothing");
    assert!(t.notice_text().contains("program is running"));
}

#[test]
fn a_folder_with_no_folders_says_so() {
    let fake = FakeGit::new("folder-none");
    let Some((mut t, a)) = in_folders(&fake, &[]) else {
        return;
    };
    assert!(Path::new(&a).is_dir());
    press_folder(&mut t);
    assert!(!menu_is_up(&t));
    assert_eq!(t.input(), "", "the cd is gone");
    assert_eq!(t.notice_text(), "no folders here");
}

#[test]
fn from_the_changes_column_the_shell_takes_the_focus_and_the_menu() {
    let fake = FakeGit::new("folder-column");
    let Some((mut t, _)) = in_folders(&fake, &["alpha", "beta"]) else {
        return;
    };
    let (x, y) = on_chip(&t, ChipKind::Changes);
    t.click(x, y);
    t.settle_git();
    assert!(
        t.app.surface_in_focus().is_some(),
        "the column has the focus"
    );
    press_folder(&mut t);
    assert!(t.app.surface_in_focus().is_none(), "the shell has it back");
    assert!(menu_is_up(&t));
    assert_eq!(t.input(), "cd ");
}
