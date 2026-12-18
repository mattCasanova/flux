//! The footer strip's chips: what they say of the shell in front, and
//! a press on them. Each test stands in a fake git.

use std::path::Path;

use flux_renderer::ChipKind;

use crate::keys::Action;

use super::super::fake_git::{FakeGit, TWO_FILES};
use super::super::test_app::{RUNNING, TestApp};

/// What `git status` prints of a repository on `main` with nothing
/// changed.
const CLEAN: &str = "# branch.oid 0123456789abcdef0123456789abcdef01234567\0# branch.head main\0";

/// The same, its head detached at that commit.
const DETACHED: &str =
    "# branch.oid 0123456789abcdef0123456789abcdef01234567\0# branch.head (detached)\0";

/// What `TWO_FILES` counts: two files, and no line counted.
const TWO_FILES_COUNT: &str = "2 · +0 \u{2212}0";

/// A chip as the strip shows it: what it is, its words, and whether
/// it is marked.
type Shown = (ChipKind, String, bool);

/// The chips the strip shows now.
fn chips(t: &TestApp) -> Vec<Shown> {
    t.app
        .footer_view()
        .chips
        .into_iter()
        .map(|chip| (chip.kind, chip.text, chip.hovered))
        .collect()
}

fn folder_chip(folder: &Path) -> Shown {
    (ChipKind::Folder, folder.display().to_string(), false)
}

fn branch_chip(name: &str) -> Shown {
    (ChipKind::Branch, name.to_owned(), false)
}

fn count_chip(words: &str, hovered: bool) -> Shown {
    (ChipKind::Changes, words.to_owned(), hovered)
}

/// An app with the strip shown and `fake` stood in, at a prompt.
fn with_strip(fake: &FakeGit) -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.app.prefs.config.footer.show = true;
    t.app.apply_window_layout();
    t.stand_in_git(fake);
    Some(t)
}

/// The same, its shell in `folder`, and git's answers taken.
pub(super) fn strip_in(fake: &FakeGit, folder: &Path) -> Option<TestApp> {
    let mut t = with_strip(fake)?;
    t.cd(0, folder);
    t.settle_git();
    Some(t)
}

/// A point on the chip `kind` as drawn, a little in from its left.
pub(super) fn on_chip(t: &TestApp, kind: ChipKind) -> (f64, f64) {
    let strip = t.app.footer_rect().unwrap();
    let renderer = t.app.view.renderer.as_ref().unwrap();
    let y = strip.y + strip.height / 2.0;
    let mut x = strip.x;
    while renderer.footer_hit(x, y) != Some(kind) {
        x += 1.0;
        assert!(x < strip.x + strip.width, "no {kind:?} chip drawn");
    }
    (f64::from(x + 2.0), f64::from(y))
}

#[test]
fn the_folder_chip_is_there_before_git_answers() {
    let fake = FakeGit::new("strip-before");
    let a = fake.repository("a", TWO_FILES);
    let Some(mut t) = with_strip(&fake) else {
        return;
    };
    fake.hold();
    t.cd(0, &a);
    assert_eq!(chips(&t), [folder_chip(&a)]);
    assert!(t.app.repo_in_front().is_none(), "git has not answered");
    fake.let_go();
    t.settle_git();
    let all = [
        folder_chip(&a),
        branch_chip("main"),
        count_chip(TWO_FILES_COUNT, false),
    ];
    assert_eq!(chips(&t), all);
}

/// The second tab's shell is in a repository whose head is detached,
/// with nothing changed: its commit stands for the branch, and there
/// is no count. The first tab, brought back, shows its own.
#[test]
fn the_chips_follow_the_shell_in_front() {
    let fake = FakeGit::new("strip-follow");
    let (a, b) = (
        fake.repository("a", TWO_FILES),
        fake.repository("b", DETACHED),
    );
    let Some(mut t) = strip_in(&fake, &a) else {
        return;
    };
    t.act(Action::NewTab);
    t.cd(1, &b);
    t.settle_git();
    assert_eq!(chips(&t), [folder_chip(&b), branch_chip("0123456")]);
    t.app.select_tab(0);
    t.settle_git();
    let first = [
        folder_chip(&a),
        branch_chip("main"),
        count_chip(TWO_FILES_COUNT, false),
    ];
    assert_eq!(chips(&t), first);
}

#[test]
fn no_count_chip_at_zero_changes() {
    let fake = FakeGit::new("strip-clean");
    let a = fake.repository("a", CLEAN);
    let Some(t) = strip_in(&fake, &a) else { return };
    assert_eq!(chips(&t), [folder_chip(&a), branch_chip("main")]);
}

/// The column has the focus, and no folder: the strip goes on showing
/// the shell beside it.
#[test]
fn the_chips_stay_on_the_shell_while_the_column_has_the_focus() {
    let fake = FakeGit::new("strip-column");
    let a = fake.repository("a", TWO_FILES);
    let Some(mut t) = strip_in(&fake, &a) else {
        return;
    };
    let before = chips(&t);
    assert_eq!(before.len(), 3, "{before:?}");
    t.act(Action::ShowChanges);
    t.settle_git();
    assert!(
        t.app.surface_in_focus().is_some(),
        "the column has the focus"
    );
    assert_eq!(chips(&t), before);
}

#[test]
fn a_click_on_the_count_opens_the_column_and_a_second_closes_it() {
    let fake = FakeGit::new("strip-click");
    let a = fake.repository("a", TWO_FILES);
    let Some(mut t) = strip_in(&fake, &a) else {
        return;
    };
    let (x, y) = on_chip(&t, ChipKind::Changes);
    let written = t.written(0);
    t.click(x, y);
    assert!(t.app.surface_in_focus().is_some(), "the column opened");
    t.settle_git();
    t.click(x, y);
    let tab = t.app.term.mux.focused_tab().unwrap();
    assert!(tab.surfaces().is_empty(), "the column closed");
    assert_eq!(t.written(0), written, "the shell heard nothing");
}

/// A press on the strip, on no chip, under the pane without the focus,
/// whose program asked for the mouse: no pane hears it, the focus
/// stays, and a drag from it into a pane selects nothing.
#[test]
fn a_press_on_the_strip_reaches_no_pane() {
    let fake = FakeGit::new("strip-press");
    let a = fake.repository("a", TWO_FILES);
    let Some(mut t) = strip_in(&fake, &a) else {
        return;
    };
    t.act(Action::SplitRight);
    for shell in [0, 1] {
        t.feed(shell, RUNNING);
        t.feed(shell, b"\x1b[?1000h");
    }
    let left = t.app.term.mux.focused_tab().unwrap().root.panes()[0].id;
    t.app.focus_leaf(left);
    let written = [t.written(0), t.written(1)];
    let strip = t.app.footer_rect().unwrap();
    let (x, y) = (
        f64::from(strip.x + strip.width - 4.0),
        f64::from(strip.y + strip.height / 2.0),
    );
    t.move_to(x, y);
    t.mouse_down();
    t.move_to(x - 40.0, 200.0);
    t.mouse_up();
    assert_eq!([t.written(0), t.written(1)], written, "a pane heard it");
    assert_eq!(
        t.app.term.mux.focused_pane().map(|pane| pane.id),
        Some(left)
    );
    for pane in t.app.term.mux.focused_tab().unwrap().root.panes() {
        assert!(!pane.terminal.has_selection(), "pane {} selects", pane.id);
    }
}

/// How many times the strip was sent to the GPU.
fn sent(t: &TestApp) -> u64 {
    t.app.view.renderer.as_ref().unwrap().footer_sent()
}

#[test]
fn each_chip_is_marked_under_the_pointer() {
    let fake = FakeGit::new("strip-hover");
    let a = fake.repository("a", TWO_FILES);
    let Some(mut t) = strip_in(&fake, &a) else {
        return;
    };
    let before = sent(&t);
    let (x, y) = on_chip(&t, ChipKind::Changes);
    t.move_to(x, y);
    let marked = [
        folder_chip(&a),
        branch_chip("main"),
        count_chip(TWO_FILES_COUNT, true),
    ];
    assert_eq!(chips(&t), marked, "the count alone");
    assert!(sent(&t) > before, "drawn again, marked");
    let (x, y) = on_chip(&t, ChipKind::Folder);
    t.move_to(x, y);
    let folder = (ChipKind::Folder, a.display().to_string(), true);
    let marked = [
        folder,
        branch_chip("main"),
        count_chip(TWO_FILES_COUNT, false),
    ];
    assert_eq!(chips(&t), marked, "the folder alone");
    let (x, y) = on_chip(&t, ChipKind::Branch);
    t.move_to(x, y);
    let marked = [
        folder_chip(&a),
        (ChipKind::Branch, "main".to_owned(), true),
        count_chip(TWO_FILES_COUNT, false),
    ];
    assert_eq!(chips(&t), marked, "the branch alone");
    t.move_to(x, 200.0);
    assert!(chips(&t).iter().all(|(_, _, marked)| !marked));
}
