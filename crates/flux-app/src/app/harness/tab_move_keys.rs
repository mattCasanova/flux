//! The move keys with nowhere to go. A person holds them down to send
//! a tab to the top or the bottom, so at either end of the list they
//! are still taken: the input box, a search of the history and a
//! running program never see them. Only the settings page, which is
//! no tab to move, gets them.

use flux_testlog::{at, logged};
use log::Level;
use winit::keyboard::{Key, ModifiersState};

use crate::keys::{Action, Keymap};

use super::tab_moves::Way;
use super::test_app::{PROMPT, RUNNING, TestApp};

/// Three commands run in the first tab, then `more` tabs, the last on
/// screen with "dra" typed in its box: Up at its prompt would walk
/// back through the commands and put each in place of "dra".
fn a_draft_and_a_history(more: usize) -> Option<TestApp> {
    let mut t = TestApp::new()?;
    for command in ["git pull", "cargo build", "ls -la"] {
        t.ran(command);
    }
    for shell in 1..=more {
        t.act(Action::NewTab);
        t.feed(shell, PROMPT);
    }
    t.type_text("dra");
    Some(t)
}

/// Six moves up, by each way of asking: the tab is at the top from
/// the second, and the draft is "dra" after every one, where the
/// refused key walked the history back.
#[test]
fn a_move_up_at_the_top_leaves_the_draft_alone() {
    for way in [Way::Key, Way::Menu, Way::Palette] {
        let Some(mut t) = a_draft_and_a_history(2) else {
            return;
        };
        let moving = t.tab_id(2);
        let mut seen = Vec::new();
        for _ in 0..6 {
            t.ask(Action::MoveTabUp, way);
            assert_eq!(t.tab_id(t.current_tab()), moving, "{way:?}");
            seen.push((t.current_tab(), t.input()));
        }
        let dra = |at: usize| (at, "dra".to_owned());
        assert_eq!(
            seen,
            [dra(1), dra(0), dra(0), dra(0), dra(0), dra(0)],
            "{way:?}"
        );
    }
}

/// With one tab, the common case, neither move has anywhere to go,
/// and neither walks the history, by its key or the menu bar.
#[test]
fn with_one_tab_the_moves_leave_the_draft_alone() {
    for way in [Way::Key, Way::Menu] {
        let Some(mut t) = a_draft_and_a_history(0) else {
            return;
        };
        for action in [Action::MoveTabUp, Action::MoveTabUp, Action::MoveTabDown] {
            t.ask(action, way);
            assert_eq!(t.input(), "dra", "{action:?} by {way:?}");
        }
    }
}

/// A search of the history stays open through a move that has nowhere
/// to go, with what it found still in the box.
#[test]
fn a_refused_move_leaves_a_history_search_open() {
    let Some(mut t) = a_draft_and_a_history(2) else {
        return;
    };
    t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
    t.type_text("git");
    let found = t.input();
    assert!(t.app.term.searching_history());
    t.act(Action::MoveTabDown);
    assert!(t.app.term.searching_history(), "the search was ended");
    assert_eq!(t.input(), found);
    assert_eq!(t.current_tab(), 2, "the last tab, still last");
}

/// In the Linux layout a refused Ctrl+Shift+Page Down would reach a
/// running program as a page key (`ESC[6;6~`). Taken, it sends the
/// program nothing, and nor does a move that happens.
#[test]
fn a_running_program_is_sent_nothing_by_a_move() {
    let Some(mut t) = TestApp::new() else { return };
    t.app.prefs.keymap = Keymap::defaults_for(false);
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.feed(1, RUNNING);
    let before = t.written(1).len();
    t.act(Action::MoveTabDown);
    assert_eq!(t.current_tab(), 1, "refused: the last tab");
    t.act(Action::MoveTabUp);
    assert_eq!(t.current_tab(), 0, "moved: now the first");
    t.act(Action::MoveTabUp);
    assert_eq!(t.written(1).split_off(before), "", "sent to the program");
}

/// One press runs the move once: with nowhere to go it is not run
/// again as the key goes on. Seen through a shell the groups do not
/// cover, whose every step is said.
#[test]
fn a_press_runs_the_move_once() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    // The shell and the page change places: the shell is past the
    // group's one slot.
    let mux = &mut t.app.term.mux;
    mux.tabs.swap(0, 1);
    mux.current_tab = 1;
    for action in [Action::MoveTabUp, Action::MoveTabDown] {
        let ((), log) = logged(|| t.act(action));
        let errors = at(&log, Level::Error);
        let said = errors.iter().filter(|line| line.contains("is in no group"));
        assert_eq!(said.count(), 1, "{action:?}: {errors:?}");
    }
}

/// While a name is typed in a row of the sidebar, neither move runs,
/// by its key or by the menu bar: the middle tab of three stays where
/// it is, and the field keeps what was typed.
#[test]
fn a_name_being_typed_holds_the_tab_in_its_place() {
    for rename in [Action::RenameTab, Action::RenameGroup] {
        let Some(mut t) = a_draft_and_a_history(2) else {
            return;
        };
        t.app.select_tab(1);
        let before = t.arranged();
        t.rename(rename);
        t.type_text("api");
        for action in [Action::MoveTabUp, Action::MoveTabDown] {
            t.act(action);
            t.pick_in_menu_bar(action);
            assert_eq!(t.arranged(), before, "{action:?} in {rename:?}");
            assert_eq!(t.field(), ("api".into(), 3), "{action:?} in {rename:?}");
        }
    }
}
