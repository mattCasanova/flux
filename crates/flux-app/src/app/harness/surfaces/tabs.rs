//! The column and its tab: closing either, the tab's name, folder and
//! title, new tabs, quitting, switching and moving tabs, and the saved
//! session.

use log::Level;

use crate::keys::Action;

use super::super::groups::two_groups;
use super::super::scratch::Scratch;
use super::super::test_app::{PROMPT, RUNNING, TestApp};
use super::column_app;

/// Two tabs, the second, in front, with the changes column open and
/// in focus beside its shell (shell 1).
fn second_tab_with_column() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.act(Action::ShowChanges);
    assert_eq!(t.swept(), 1);
    Some(t)
}

/// With a command running in the shell, Close pane on the column
/// closes the column alone and asks nothing; the shell has the focus.
#[test]
fn close_pane_on_the_column_asks_nothing() {
    let Some(mut t) = column_app() else { return };
    t.feed(0, RUNNING);
    t.act(Action::ClosePane);
    assert_eq!((t.tabs(), t.leaves()), (1, 1));
    assert_eq!(t.app.notices.asked_about(), None, "a question");
    assert_eq!(t.focused(), Some(t.pane_id(0)));
}

/// Close pane on the tab's last shell closes the tab, column and all,
/// and the app keeps nothing of the column.
#[test]
fn close_pane_on_the_last_shell_closes_the_tab_and_its_column() {
    let Some(mut t) = second_tab_with_column() else {
        return;
    };
    t.act(Action::FocusPaneLeft);
    t.act(Action::ClosePane);
    assert_eq!(t.tabs(), 1);
    assert_eq!(t.swept(), 0);
}

/// The tab's last shell exiting closes the tab, column and all, and
/// the app keeps nothing of the column.
#[test]
fn the_last_shell_exiting_closes_the_tab_and_its_column() {
    let Some(mut t) = second_tab_with_column() else {
        return;
    };
    t.exit(1);
    assert_eq!(t.tabs(), 1);
    assert_eq!(t.swept(), 0);
}

/// A tab closed while another is in front takes its column with it:
/// the sweep drops what it showed, and says nothing is wrong.
#[test]
fn the_sweep_drops_the_column_of_a_tab_closed_behind() {
    let Some(mut t) = column_app() else { return };
    t.act(Action::NewTab);
    let (swept, log) = flux_testlog::logged(|| {
        t.app.close_tab_at(0);
        t.swept()
    });
    assert_eq!((t.tabs(), swept), (1, 0));
    assert!(flux_testlog::at(&log, Level::Error).is_empty(), "{log:?}");
}

/// With the column in focus the tab is still called what its shell
/// says: the sidebar shows the same folder and git branch, and the
/// window the same title, as with the shell in focus.
#[test]
fn the_tab_keeps_its_name_and_branch() {
    let scratch = Scratch::new("column-branch");
    let repo = scratch.folder("repo");
    let head = scratch.folder("repo/.git").join("HEAD");
    std::fs::write(head, "ref: refs/heads/feature\n").unwrap();
    let Some(mut t) = TestApp::new() else { return };
    t.cd(0, &repo);
    let before = (t.drawn_entries(), t.app.window_title());
    let shown = format!("{before:?}");
    assert!(
        shown.contains("feature") && shown.contains("repo"),
        "{shown}"
    );
    t.act(Action::ShowChanges);
    assert_eq!((t.drawn_entries(), t.app.window_title()), before);
}

/// With the column in focus, the title the program running in the
/// shell sets names the tab and the window, before the shell's folder.
#[test]
fn a_title_from_the_shell_in_front_reaches_the_window() {
    let scratch = Scratch::new("column-title");
    let folder = scratch.folder("work");
    let Some(mut t) = TestApp::new() else { return };
    t.stop_clock();
    t.cd(0, &folder);
    t.act(Action::ShowChanges);
    t.feed(0, RUNNING);
    t.command_under_way();
    t.feed(0, b"\x1b]2;notes.md - vim\x07");
    assert!(
        t.app.surface_in_focus().is_some(),
        "the column has the focus"
    );
    let title = t.app.window_title();
    assert!(title.contains("notes.md - vim"), "{title:?}");
}

/// From the column, a new tab starts in the folder the shell in front
/// is in, and a new pane is first made at that shell's size.
#[test]
fn new_tab_from_the_column_opens_in_the_shells_folder() {
    let scratch = Scratch::new("column-folder");
    let folder = scratch.folder("work");
    let Some(mut t) = TestApp::new() else { return };
    t.cd(0, &folder);
    t.act(Action::ShowChanges);
    let terminal = &t.app.term.shell_in_front().unwrap().terminal;
    let size = (terminal.cols(), terminal.rows());
    assert_ne!(size, (80, 24), "a size of its own");
    assert_eq!(t.app.term.grid_dims_for_new_pane(), size);
    t.act(Action::NewTab);
    assert_eq!(t.started_in(1), Some(folder));
}

/// Quit with a command running in the shell beside the column names
/// that command once, in the tab the shell's folder names.
#[test]
fn quit_lists_a_running_shell_once_with_the_column_open() {
    let scratch = Scratch::new("column-quit");
    let folder = scratch.folder("work");
    let Some(mut t) = TestApp::new() else { return };
    t.cd(0, &folder);
    t.act(Action::ShowChanges);
    t.feed(0, RUNNING);
    t.act(Action::Quit);
    assert!(!t.app.quitting);
    let dialog = t.app.quit_question().unwrap();
    assert_eq!(dialog.title, "1 command is still running");
    assert_eq!(dialog.lines.len(), 1, "{:?}", dialog.lines);
    assert!(dialog.lines[0].ends_with("— work"), "{:?}", dialog.lines);
}

/// Away to another tab and back: the column is there, with the focus,
/// and the app keeps what it shows while its tab is behind.
#[test]
fn switching_tabs_keeps_the_column_and_its_focus() {
    let Some(mut t) = column_app() else { return };
    let (id, _) = t.column().unwrap();
    t.act(Action::NewTab);
    assert_eq!(t.column(), None);
    assert_eq!(t.swept(), 1, "kept while behind");
    t.act(Action::PrevTab);
    assert_eq!(t.app.surface_in_focus(), Some(id));
    assert_eq!(t.swept(), 1);
}

/// The tab moved up into the group above takes its column, with the
/// focus, and the app keeps what it shows.
#[test]
fn moving_the_tab_to_another_group_keeps_the_column() {
    let Some(mut t) = two_groups() else { return };
    t.act(Action::ShowChanges);
    let (id, _) = t.column().unwrap();
    t.act(Action::MoveTabUp);
    t.act(Action::MoveTabUp);
    assert_eq!(t.group_tabs(), [0..2, 2..3]);
    assert_eq!(t.app.surface_in_focus(), Some(id));
    assert_eq!(t.swept(), 1);
}

/// The saved session holds the shells and not the column: launched
/// again, the tab has its shell alone.
#[test]
fn a_saved_session_restores_the_shells_not_the_column() {
    let scratch = Scratch::new("column-session");
    let Some(mut t) = TestApp::launch(&scratch) else {
        return;
    };
    t.act(Action::ShowChanges);
    assert_eq!(t.leaves(), 2);
    t.settle();
    t.quit();
    let again = TestApp::launch(&scratch).unwrap();
    assert_eq!((again.tabs(), again.panes(), again.leaves()), (1, 1, 1));
}

/// A surface the mux holds that the app opened none of is a bug: Show
/// changes says so, closes it, and opens one column in its place, never
/// a second beside it.
#[test]
fn show_changes_closes_a_surface_the_app_did_not_open() {
    let Some(mut t) = TestApp::new() else { return };
    let stray = t.app.term.mux.open_surface_at_edge(0.45).unwrap();
    let ((), log) = flux_testlog::logged(|| t.act(Action::ShowChanges));
    let said = format!(
        "surface {stray} is in the tab in front, and the app opened no such surface: it is closed"
    );
    assert_eq!(flux_testlog::at(&log, Level::Error), [said.as_str()]);
    let (column, _) = t.column().unwrap();
    assert_ne!(column, stray);
    assert_eq!((t.leaves(), t.swept()), (2, 1));
}

/// A shell beside the column exits while the palette is open: the
/// palette stays, as it does over shells alone. Only the completion
/// menu and the find bar, a pane's own, go when the focus moves.
#[test]
fn a_shell_exiting_beside_the_column_leaves_the_palette_open() {
    let Some(mut t) = column_app() else { return };
    t.act(Action::SplitDown);
    t.act(Action::FocusPaneRight);
    assert!(t.app.surface_in_focus().is_some());
    t.act(Action::CommandPalette);
    t.exit(1);
    assert_eq!(t.panes(), 1);
    assert!(t.overlay(), "the palette closed");
}
