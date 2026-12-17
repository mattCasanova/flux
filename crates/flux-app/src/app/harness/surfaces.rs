//! The changes column as a surface of a tab: Show changes opens it at
//! the tab's right edge with the focus, it takes keys, presses and the
//! wheel from the shells, and the tab, its name and its session go on
//! as they did. By area: keys, the pointer, what is drawn, and tabs.

mod drawing;
mod keys;
mod pointer;
mod raw_mode;
mod tabs;

use flux_types::Rect;

use crate::keys::Action;

use super::test_app::TestApp;

/// One shell at its prompt, and the changes column open beside it
/// with the focus.
fn column_app() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    t.act(Action::ShowChanges);
    assert!(
        t.app.surface_in_focus().is_some(),
        "the column has the focus"
    );
    Some(t)
}

impl TestApp {
    /// The surface of the tab in front, the changes column: its id and
    /// where it is laid out.
    fn column(&self) -> Option<(u64, Rect)> {
        let tab = self.app.term.mux.focused_tab().unwrap();
        let surfaces = tab.surfaces();
        assert!(surfaces.len() < 2, "one column at most: {surfaces:?}");
        surfaces
            .first()
            .map(|surface| (surface.id(), surface.viewport()))
    }

    /// The middle of the column.
    fn in_column(&self) -> (f64, f64) {
        let (_, rect) = self.column().expect("a column is open");
        middle(rect)
    }

    /// The middle of shell `i` of the tab in front, in layout order.
    fn in_shell(&self, i: usize) -> (f64, f64) {
        middle(self.app.term.mux.focused_tab().unwrap().root.panes()[i].viewport)
    }

    /// How many leaves, shells and surfaces, the tab in front holds.
    fn leaves(&self) -> usize {
        self.app.term.mux.focused_tab().unwrap().root.leaves().len()
    }

    /// The id of shell `i` of the tab in front, in layout order.
    fn pane_id(&self, i: usize) -> u64 {
        self.app.term.mux.focused_tab().unwrap().root.panes()[i].id
    }

    /// The focused pane's id; `None` while a surface has the focus.
    fn focused(&self) -> Option<u64> {
        self.app.term.mux.focused_pane().map(|pane| pane.id)
    }

    /// How many surfaces the app keeps what they show for, once the
    /// timers have run and swept.
    fn swept(&mut self) -> usize {
        let now = self.app.now();
        self.app.run_timers(now);
        self.app.surfaces.count()
    }
}

/// The middle of `rect`.
fn middle(rect: Rect) -> (f64, f64) {
    (
        f64::from(rect.x + rect.width * 0.5),
        f64::from(rect.y + rect.height * 0.5),
    )
}
