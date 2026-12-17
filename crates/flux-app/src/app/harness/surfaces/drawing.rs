//! What is drawn of the column and beside it: the column itself where
//! its leaf is, the focus ring around it, the zoom notice counting it,
//! the shell's cursor and colour, and the shell beside it laid out
//! anew as its program comes and goes full screen.

use flux_renderer::ChangesHit;
use flux_types::num;

use crate::keys::Action;

use super::super::test_app::{RUNNING, TestApp};
use super::column_app;

impl TestApp {
    /// What of column `id`, as last drawn, the column's middle is
    /// over.
    fn drawn_at_middle(&self, id: u64, (x, y): (f64, f64)) -> ChangesHit {
        let renderer = self.app.view.renderer.as_ref().unwrap();
        renderer.changes_hit(id, num::f32_from_f64(x), num::f32_from_f64(y))
    }
}

/// The column is drawn in its leaf's rect; it is not drawn while a
/// shell is zoomed over it, while another tab is in front, or once it
/// is closed, and is drawn again when it is back on screen.
#[test]
fn the_column_is_drawn_where_its_leaf_is() {
    let Some(mut t) = column_app() else { return };
    let (id, _) = t.column().unwrap();
    let middle = t.in_column();
    let seen = |t: &mut TestApp, step: Option<Action>, drawn: ChangesHit| {
        if let Some(action) = step {
            t.act(action);
        }
        assert_eq!(t.drawn_at_middle(id, middle), drawn, "after {step:?}");
    };
    seen(&mut t, None, ChangesHit::Column);
    seen(&mut t, Some(Action::FocusPaneLeft), ChangesHit::Column);
    seen(&mut t, Some(Action::ZoomPane), ChangesHit::Outside);
    seen(&mut t, Some(Action::ZoomPane), ChangesHit::Column);
    seen(&mut t, Some(Action::NewTab), ChangesHit::Outside);
    seen(&mut t, Some(Action::PrevTab), ChangesHit::Column);
    seen(&mut t, Some(Action::FocusPaneRight), ChangesHit::Column);
    seen(&mut t, Some(Action::ClosePane), ChangesHit::Outside);
}

/// The focus ring goes around the column while it has the focus, and
/// back around the shell when the shell has it.
#[test]
fn the_ring_follows_the_column() {
    let Some(mut t) = column_app() else { return };
    let ring = |t: &TestApp| crate::app::layout::focus_frame(t.app.term.mux.focused_tab().unwrap());
    let (_, column) = t.column().unwrap();
    assert_eq!(ring(&t), Some(column));
    t.act(Action::FocusPaneLeft);
    let shell = t.app.term.mux.focused_pane().unwrap().viewport;
    assert_eq!(ring(&t), Some(shell));
}

/// A shell zoomed beside the column hides one pane, the column; the
/// column zoomed over two shells hides two.
#[test]
fn the_zoom_notice_counts_the_column() {
    let Some(mut t) = column_app() else { return };
    t.act(Action::FocusPaneLeft);
    t.act(Action::ZoomPane);
    assert_eq!(t.notice_text(), "zoomed — 1 pane hidden");
    t.act(Action::ZoomPane);
    t.act(Action::SplitDown);
    t.act(Action::FocusPaneRight);
    assert!(t.app.surface_in_focus().is_some());
    t.act(Action::ZoomPane);
    assert_eq!(t.notice_text(), "zoomed — 2 panes hidden");
}

/// With a program running in the shell, which has the keys: while the
/// column has the focus no shell shows its cursor, and the shell gives
/// the window's padding its colour; with the focus back, the shell
/// shows its cursor.
#[test]
fn no_shell_shows_a_cursor_while_the_column_has_the_focus() {
    let Some(mut t) = column_app() else { return };
    t.feed(0, RUNNING);
    let view = |t: &TestApp| {
        let tab = t.app.term.mux.focused_tab().unwrap();
        let front = tab.shell_in_front().map(|pane| pane.id);
        let view = crate::app::display::pane_view(
            tab.root.panes()[0],
            tab.focus,
            front,
            crate::app::display::heading_look(&t.app.prefs.theme),
            0.0,
        );
        (view.show_cursor, view.drives_clear_color)
    };
    assert_eq!(view(&t), (false, true));
    t.act(Action::FocusPaneLeft);
    assert_eq!(view(&t), (true, true));
}

/// While the column has the focus, the shell beside it enters the alt
/// screen: its input bar goes and its grid takes the room; it leaves
/// the alt screen: the bar is back.
#[test]
fn the_shell_beside_the_column_follows_its_alt_screen() {
    let Some(mut t) = column_app() else { return };
    t.feed(0, RUNNING);
    let rows = |t: &TestApp| t.app.term.shell_in_front().unwrap().terminal.rows();
    let with_bar = rows(&t);
    t.feed(0, b"\x1b[?1049h");
    assert!(
        rows(&t) > with_bar,
        "{} rows, {with_bar} with the bar",
        rows(&t)
    );
    t.feed(0, b"\x1b[?1049l");
    assert_eq!(rows(&t), with_bar);
}
