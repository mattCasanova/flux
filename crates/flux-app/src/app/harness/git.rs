//! When the app asks git, and that it never waits for it: each test
//! stands in a fake git and counts its calls.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flux_git::{AskError, RootIs};
use winit::event::WindowEvent;

use crate::keys::Action;

use super::fake_git::{FakeGit, TWO_FILES, missing_git};
use super::test_app::{RUNNING, TestApp, finished};

/// A fake git with two repositories, `a` and `b`, and an app at a
/// prompt that asks it, its shell in `a` and git's answers taken.
/// The app is the last field, so it is dropped first.
struct InRepo {
    fake: FakeGit,
    a: PathBuf,
    b: PathBuf,
    t: TestApp,
}

/// See [`InRepo`]; `name` names the scratch folder.
fn in_repo(name: &str) -> Option<InRepo> {
    let fake = FakeGit::new(name);
    let (a, b) = (
        fake.repository("a", TWO_FILES),
        fake.repository("b", TWO_FILES),
    );
    let t = app_in(&fake, &a)?;
    Some(InRepo { fake, a, b, t })
}

/// An app at a prompt with `fake` stood in, its shell in `folder`,
/// and git's answers to that taken.
fn app_in(fake: &FakeGit, folder: &Path) -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.stand_in_git(fake);
    t.cd(0, folder);
    t.settle_git();
    Some(t)
}

/// Shell `index` runs a command, which ends.
fn command_ends(t: &mut TestApp, index: usize) {
    t.feed(index, RUNNING);
    t.feed(index, &finished(0));
}

/// The second tab, its shell in `folder`, is opened; the first is
/// brought back to the front, and git's answers are taken.
fn second_tab_in(t: &mut TestApp, folder: &Path) {
    t.act(Action::NewTab);
    t.cd(1, folder);
    t.app.select_tab(0);
    t.settle_git();
}

/// Do `step`, take git's answers, and say how many more times `git
/// status` was run in `root`.
fn status_runs(
    fake: &FakeGit,
    root: &Path,
    t: &mut TestApp,
    step: impl FnOnce(&mut TestApp),
) -> usize {
    let before = fake.count("status", root);
    step(t);
    t.settle_git();
    fake.count("status", root) - before
}

#[test]
fn a_commands_end_asks_its_repository_and_no_other() {
    let Some(InRepo { fake, a, b, mut t }) = in_repo("command-end") else {
        return;
    };
    second_tab_in(&mut t, &b);
    let b_before = fake.count("status", &b);
    assert_eq!(b_before, 1, "read once on the way");
    let ran = status_runs(&fake, &a, &mut t, |t| command_ends(t, 0));
    assert_eq!(ran, 1, "the shell's own repository");
    assert_eq!(fake.count("status", &b), b_before, "no other");
    assert_eq!(fake.count("rev-parse", &a), 1, "its root was known");
}

/// Ten commands end while the first status is held: one run in
/// flight, one more after it.
#[test]
fn ten_ends_in_a_burst_make_at_most_two_runs() {
    let Some(InRepo { fake, a, mut t, .. }) = in_repo("burst") else {
        return;
    };
    let ran = status_runs(&fake, &a, &mut t, |t| {
        fake.hold();
        for _ in 0..10 {
            command_ends(t, 0);
        }
        fake.let_go();
    });
    assert_eq!(ran, 2);
}

#[test]
fn a_cd_into_another_repository_asks_the_new_one() {
    let Some(InRepo { fake, a, b, mut t }) = in_repo("cd") else {
        return;
    };
    assert_eq!(fake.count("status", &b), 0);
    assert_eq!(status_runs(&fake, &b, &mut t, |t| t.cd(0, &b)), 1);
    assert_eq!(fake.count("rev-parse", &b), 1);
    assert_eq!(fake.count("status", &a), 1, "the old one is not read again");
}

#[test]
fn a_tab_brought_to_the_front_asks_once() {
    let Some(InRepo { fake, b, mut t, .. }) = in_repo("tab-front") else {
        return;
    };
    second_tab_in(&mut t, &b);
    assert_eq!(status_runs(&fake, &b, &mut t, |t| t.app.select_tab(1)), 1);
    let again = status_runs(&fake, &b, &mut t, |t| t.app.select_tab(1));
    assert_eq!(again, 0, "already in front");
}

/// Two shells of one tab in one folder: moving the focus between
/// them reads nothing again.
#[test]
fn a_focus_move_between_two_shells_of_one_folder_asks_nothing_new() {
    let Some(InRepo { fake, a, mut t, .. }) = in_repo("focus-move") else {
        return;
    };
    t.act(Action::SplitRight);
    t.cd(1, &a);
    t.settle_git();
    let ran = status_runs(&fake, &a, &mut t, |t| {
        t.act(Action::FocusPaneLeft);
        t.act(Action::FocusPaneRight);
    });
    assert_eq!(ran, 0);
}

#[test]
fn a_folder_in_no_repository_is_asked_once() {
    let fake = FakeGit::new("plain");
    let plain = fake.plain("plain");
    let Some(mut t) = app_in(&fake, &plain) else {
        return;
    };
    command_ends(&mut t, 0);
    command_ends(&mut t, 0);
    t.settle_git();
    assert_eq!(fake.count("rev-parse", &plain), 1);
    assert_eq!(fake.all_calls(), 1, "nothing else was asked");
}

/// A repository made in a folder seen as in none is found when the
/// column opens, and not by a command's end.
#[test]
fn a_person_asking_again_finds_a_repository_made_since() {
    let fake = FakeGit::new("made-since");
    let folder = fake.plain("later");
    let Some(mut t) = app_in(&fake, &folder) else {
        return;
    };
    fake.make_repository(&folder, TWO_FILES);
    command_ends(&mut t, 0);
    t.settle_git();
    assert_eq!(fake.count("rev-parse", &folder), 1, "a command's end");
    t.act(Action::ShowChanges);
    t.settle_git();
    assert_eq!(fake.count("rev-parse", &folder), 2);
    assert_eq!(fake.count("status", &folder), 1);
}

#[test]
fn opening_the_column_asks_the_front_repository() {
    let Some(InRepo { fake, a, mut t, .. }) = in_repo("column-opens") else {
        return;
    };
    let ran = status_runs(&fake, &a, &mut t, |t| t.act(Action::ShowChanges));
    assert!(t.app.surface_in_focus().is_some(), "the column is open");
    assert_eq!(ran, 1);
}

/// The column gives the focus back to the shell, then takes it again:
/// a program may have changed the files meanwhile.
#[test]
fn the_column_taking_the_focus_asks_the_front_repository() {
    let Some(InRepo { fake, a, mut t, .. }) = in_repo("column-focus") else {
        return;
    };
    t.act(Action::ShowChanges);
    let shell = t.app.term.shell_in_front().unwrap().id;
    t.app.focus_leaf(shell);
    t.settle_git();
    let ran = status_runs(&fake, &a, &mut t, |t| t.act(Action::ShowChanges));
    assert!(
        t.app.surface_in_focus().is_some(),
        "the column has the focus"
    );
    assert_eq!(ran, 1);
}

/// A commit made in an editor or another terminal shows when Flux's
/// window comes back to the front.
#[test]
fn the_window_gaining_the_focus_asks_the_front_repository() {
    let Some(InRepo { fake, a, mut t, .. }) = in_repo("window-focus") else {
        return;
    };
    let lost = status_runs(&fake, &a, &mut t, |t| {
        t.app.on_window_event(WindowEvent::Focused(false));
    });
    assert_eq!(lost, 0, "losing it asks nothing");
    let gained = status_runs(&fake, &a, &mut t, |t| {
        t.app.on_window_event(WindowEvent::Focused(true));
    });
    assert_eq!(gained, 1);
}

/// git held still: a key typed to a running program is written to the
/// shell before git answers.
#[test]
fn a_key_typed_while_git_runs_reaches_the_shell_at_once() {
    let Some(InRepo { fake, mut t, .. }) = in_repo("key-at-once") else {
        return;
    };
    fake.hold();
    command_ends(&mut t, 0);
    t.feed(0, RUNNING);
    t.type_text("q");
    assert!(t.written(0).ends_with('q'), "{:?}", t.written(0));
    assert!(!t.app.git.wait_idle(Duration::ZERO), "git still runs");
    fake.let_go();
    t.settle_git();
}

/// The test app's own git is a path that does not exist: asking it
/// starts nothing, and the folder is said to have no git.
#[test]
fn with_no_git_stood_in_no_process_starts() {
    let Some(mut t) = TestApp::new() else { return };
    let folder: PathBuf = std::env::temp_dir();
    t.cd(0, &folder);
    t.settle_git();
    let known = t.app.git.hub().root_known(&folder).unwrap();
    let RootIs::Not(AskError::NoGit(program)) = known else {
        panic!("git was found: {known:?}")
    };
    assert_eq!(*program, missing_git(), "the stand-in path");
}

/// The app is dropped while git is held: the drop stops it and
/// returns, long before the fake would let go.
#[test]
fn dropping_the_app_while_git_runs_returns() {
    let Some(InRepo { fake, t, .. }) = in_repo("drop") else {
        return;
    };
    let mut t = t;
    fake.hold();
    command_ends(&mut t, 0);
    let began = Instant::now();
    drop(t);
    assert!(
        began.elapsed() < Duration::from_secs(5),
        "{:?}",
        began.elapsed()
    );
    fake.let_go();
}
