//! Show changes by its key, the menu bar and the palette, and what the
//! keys do with the column in focus.

use log::Level;
use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::app::PopupState;
use crate::app::surface::{OnSurface, on_surface};
use crate::keys::{Action, NO_DEFAULT_CHORD};

use super::super::file_drop::PHOTO;
use super::super::scratch::Scratch;
use super::super::shared::fill_scrollback;
use super::super::tab_moves::Way;
use super::super::test_app::TestApp;
use super::column_app;

/// What the log says at warn or error.
fn loud(log: &[(Level, String)]) -> Vec<&(Level, String)> {
    log.iter()
        .filter(|(level, _)| *level <= Level::Warn)
        .collect()
}

impl TestApp {
    /// What shell `id`, wherever it is, has been sent, has in its box,
    /// has scrolled to, and has of its blocks: the picked one, and the
    /// last one's output.
    fn shell_state(&self, id: u64) -> (String, String, usize, bool, Option<String>) {
        let tabs = &self.app.term.mux.tabs;
        let pane = tabs.iter().find_map(|tab| tab.root.find(id)).unwrap();
        let terminal = &pane.terminal;
        (
            self.written(0),
            pane.input.buffer().to_string(),
            terminal.display_offset(),
            terminal.has_block_selection(),
            terminal.last_block_output(),
        )
    }
}

/// Once: the column opens at the tab's right edge with 45% of the
/// room the gap leaves, and has the focus. From the shell, again: it
/// has the focus, still open. Again: it closes, the shell has the
/// focus, and once the timers have run the app keeps nothing of it.
#[test]
fn show_changes_opens_focuses_and_closes() {
    let Some(mut t) = TestApp::new() else { return };
    let room = t.app.term.mux.focused_tab().unwrap().content();
    let shell = t.focused();
    t.act(Action::ShowChanges);
    assert_eq!(t.leaves(), 2);
    let (id, column) = t.column().unwrap();
    assert_eq!(t.app.surface_in_focus(), Some(id));
    let gutter = flux_mux::split_gutter(t.app.view.screen.scale);
    let right = room.x + room.width;
    assert!(
        (column.x + column.width - right).abs() < 0.01,
        "{column:?} in {room:?}"
    );
    let share = (room.width - gutter) * 0.45;
    assert!((column.width - share).abs() < 0.5, "{column:?} in {room:?}");

    t.act(Action::FocusPaneLeft);
    assert_eq!(t.focused(), shell);
    t.act(Action::ShowChanges);
    assert_eq!(t.app.surface_in_focus(), Some(id), "focused, not closed");
    assert_eq!(t.leaves(), 2);
    t.act(Action::ShowChanges);
    assert_eq!((t.leaves(), t.focused()), (1, shell));
    assert_eq!(t.swept(), 0);
}

/// The chord, the menu bar's row and the palette each open it.
#[test]
fn the_chord_the_menu_row_and_the_palette_do_the_same() {
    for way in [Way::Key, Way::Menu, Way::Palette] {
        let Some(mut t) = TestApp::new() else { return };
        t.ask(Action::ShowChanges, way);
        assert_eq!(t.leaves(), 2, "{way:?}");
        assert!(t.app.surface_in_focus().is_some(), "{way:?}");
    }
}

/// With a command half typed in the shell, the column takes the
/// focus: letters, Enter, a paste, Tab, the arrows, Backspace, Ctrl+R
/// and Esc reach no shell and no box, open no popup, and nothing is
/// logged at warn or error. What stops a byte is the helpers in
/// `terminals.rs` answering none, as no pane has the focus; the early
/// return in `key_taken_in_front` guards against a later change that
/// points them at a shell. Its wrong build is the helpers reading
/// `shell_in_front`.
#[test]
fn nothing_typed_with_the_column_in_focus_reaches_a_shell() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("echo hi");
    t.copied.lock().unwrap().push("pasted".into());
    let shell = t.pane_id(0);
    t.act(Action::ShowChanges);
    let before = t.shell_state(shell);
    let ((), log) = flux_testlog::logged(|| {
        t.type_text("ls");
        t.key(NamedKey::Enter);
        t.act(Action::Paste);
        for key in [
            NamedKey::Tab,
            NamedKey::ArrowUp,
            NamedKey::ArrowDown,
            NamedKey::ArrowLeft,
            NamedKey::ArrowRight,
            NamedKey::Backspace,
        ] {
            t.key(key);
        }
        t.chord(ModifiersState::CONTROL, Key::Character("r".into()));
        t.key(NamedKey::Escape);
    });
    assert_eq!(t.shell_state(shell), before);
    assert_eq!(before.1, "echo hi");
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    assert!(loud(&log).is_empty(), "{log:?}");
}

/// Every action with a chord but those that end the app or the tab,
/// or move it, and Open config, which asks the desktop, run by its key on a fresh app with the column in
/// focus: the shell that was in front, found by its id, is sent no
/// byte, and its box, its scroll and its blocks are as they were;
/// nothing is logged at warn or error; and an action that has nothing
/// to act on leaves the column open with the focus. The shell is at
/// the bottom of its scrollback, where a new size (a split, the
/// text's size) leaves it, and from where a scroll up would move it.
#[test]
fn every_action_with_the_column_in_focus_sends_no_shell_a_byte() {
    let left_out = [
        Action::Quit,
        Action::CloseTab,
        Action::MoveTabUp,
        Action::MoveTabDown,
        Action::OpenConfig,
    ];
    let tried = Action::ALL
        .iter()
        .filter(|action| !left_out.contains(action) && !NO_DEFAULT_CHORD.contains(action));
    for action in tried {
        let Some(mut t) = TestApp::new() else { return };
        fill_scrollback(&mut t, 0);
        t.type_text("echo hi");
        let shell = t.pane_id(0);
        t.act(Action::ShowChanges);
        let (column, before) = (t.app.surface_in_focus(), t.shell_state(shell));
        let ((), log) = flux_testlog::logged(|| t.act(*action));
        assert_eq!(t.shell_state(shell), before, "{action:?}");
        assert!(loud(&log).is_empty(), "{action:?}: {log:?}");
        if matches!(on_surface(*action), OnSurface::HasNothingToActOn) {
            assert_eq!(t.app.surface_in_focus(), column, "{action:?}");
        }
    }
}

/// One shell and the column: Cmd+Right from the shell reaches the
/// column, Cmd+Left leaves it, and typing reaches the box again. Two
/// shells stacked beside the column: left from the column reaches the
/// top one, the first in layout order.
#[test]
fn focus_moves_into_and_out_of_the_column() {
    let Some(mut t) = column_app() else { return };
    let shell = t.pane_id(0);
    t.act(Action::FocusPaneLeft);
    assert_eq!(t.focused(), Some(shell));
    t.act(Action::FocusPaneRight);
    assert!(t.app.surface_in_focus().is_some(), "into the column");
    t.act(Action::FocusPaneLeft);
    t.type_text("ls");
    assert_eq!(t.input(), "ls");

    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SplitDown);
    t.act(Action::ShowChanges);
    t.act(Action::FocusPaneLeft);
    assert_eq!(t.focused(), Some(t.pane_id(0)), "the top shell");
}

/// On the settings page Show changes has nothing to act on: no column
/// opens anywhere, and nothing is logged as a refusal.
#[test]
fn show_changes_on_the_settings_page_does_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    let tabs = t.tabs();
    let ((), log) = flux_testlog::logged(|| t.act(Action::ShowChanges));
    assert!(t.app.term.settings_shown());
    assert_eq!(t.tabs(), tabs);
    let tabs = &t.app.term.mux.tabs;
    assert!(tabs.iter().all(|tab| tab.surfaces().is_empty()));
    assert!(loud(&log).is_empty(), "{log:?}");
}

/// A split asked for with the column in focus splits the shell in
/// front: two shells left of the column, the new one with the focus,
/// the column where it was, and nothing logged at warn or error.
#[test]
fn split_with_the_column_in_focus_splits_the_shell_in_front() {
    let Some(mut t) = column_app() else { return };
    let column = t.column();
    let ((), log) = flux_testlog::logged(|| t.act(Action::SplitRight));
    assert_eq!((t.panes(), t.leaves()), (2, 3));
    assert_eq!(t.focused(), Some(t.pane_id(1)), "the new shell");
    assert_eq!(t.column(), column);
    assert!(loud(&log).is_empty(), "{log:?}");
}

/// A completion menu open in the shell goes when the column takes the
/// focus, closed on purpose and not as a menu with no room left (no
/// pane has the focus): no key of the column's goes to it. Asked for
/// by the menu bar, whose row presses no modifier key of its own: a
/// key press would close the menu first.
#[test]
fn the_completion_menu_goes_when_the_column_takes_the_focus() {
    let scratch = Scratch::new("column-completion");
    let Some(mut t) = TestApp::new() else { return };
    let here = scratch.folder("here");
    for name in ["here/alpha", "here/albatross"] {
        scratch.folder(name);
    }
    t.cd(0, &here);
    t.type_text("cd al");
    t.key(NamedKey::Tab);
    assert!(matches!(t.app.overlays.popup, PopupState::Autocomplete));
    let ((), log) = flux_testlog::logged(|| t.ask(Action::ShowChanges, Way::Menu));
    assert!(t.app.surface_in_focus().is_some());
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    let said = |(_, line): &(Level, String)| line.contains("completion menu");
    assert!(!log.iter().any(said), "{log:?}");
}

/// A file dropped with the column in focus is refused, with the notice
/// the settings page and the find bar give: the shell is sent nothing,
/// its box is as it was, and nothing is logged at error.
#[test]
fn a_drop_with_the_column_in_focus_is_refused_with_a_notice() {
    let Some(mut t) = TestApp::new() else { return };
    t.type_text("ls ");
    let shell = t.pane_id(0);
    t.act(Action::ShowChanges);
    let before = t.shell_state(shell);
    let ((), log) = flux_testlog::logged(|| t.drop_file(PHOTO));
    assert_eq!(t.notice_text(), "close the changes column first");
    assert_eq!(t.shell_state(shell), before);
    assert!(flux_testlog::at(&log, Level::Error).is_empty(), "{log:?}");
}

/// Find open on the shell, the column takes the focus: the bar closes,
/// and its highlights in the shell go with it.
#[test]
fn find_s_highlights_go_when_the_column_takes_the_focus() {
    let Some(mut t) = TestApp::new() else { return };
    fill_scrollback(&mut t, 0);
    let shell = t.pane_id(0);
    t.act(Action::Find);
    t.type_text("line 1");
    let found = |t: &TestApp| {
        let tab = t.app.term.mux.focused_tab().unwrap();
        tab.root
            .find(shell)
            .unwrap()
            .terminal
            .search_status()
            .is_some()
    };
    assert!(found(&t), "the search is on");
    t.act(Action::ShowChanges);
    assert!(matches!(t.app.overlays.popup, PopupState::Hidden));
    assert!(!found(&t), "the highlights stayed");
}
