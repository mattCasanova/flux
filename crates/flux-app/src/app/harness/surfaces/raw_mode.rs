//! A program that leaves the alt screen while the column has the
//! focus: the shell the focus goes to next keeps its selection.

use crate::keys::Action;

use super::super::shared::fill_scrollback;
use super::super::test_app::{RUNNING, TestApp};

/// A program takes the alt screen, and gives it back.
const ALT_ON: &[u8] = b"\x1b[?1049h";
const ALT_OFF: &[u8] = b"\x1b[?1049l";

/// Select across the middle of shell `i` of the tab in front.
fn select_in(t: &mut TestApp, i: usize) {
    let (x, y) = t.in_shell(i);
    t.move_to(x - 60.0, y);
    t.mouse_down();
    t.move_to(x + 60.0, y);
    t.mouse_up();
}

/// Whether shell `i` of the tab in front has a selection.
fn selects(t: &TestApp, i: usize) -> bool {
    t.app.term.mux.focused_tab().unwrap().root.panes()[i]
        .terminal
        .has_selection()
}

/// Shell A runs a full-screen program, and the column beside it has
/// the focus; the program leaves the alt screen; then shell B, at its
/// prompt with a selection, takes the focus. B's selection stays.
#[test]
fn a_shells_selection_stays_when_a_program_left_behind_the_column() {
    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::SplitRight);
    fill_scrollback(&mut t, 1);
    let (a, b) = (t.pane_id(0), t.pane_id(1));
    t.app.focus_leaf(a);
    t.feed(0, RUNNING);
    t.feed(0, ALT_ON);
    assert!(t.app.term.terminal().unwrap().is_alt_screen());
    // The column opens first: a shell resized as it opens loses its
    // selection, which is not the case here.
    t.act(Action::ShowChanges);
    t.app.focus_leaf(b);
    select_in(&mut t, 1);
    assert!(selects(&t, 1), "B has a selection");
    t.app.focus_leaf(a);
    t.act(Action::ShowChanges);
    assert!(
        t.app.surface_in_focus().is_some(),
        "the column has the focus"
    );
    t.feed(0, ALT_OFF);
    t.app.focus_leaf(b);
    assert_eq!(t.focused(), Some(b));
    assert!(selects(&t, 1), "B's selection was wiped");
}
