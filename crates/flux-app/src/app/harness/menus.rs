//! What the harness reads of an open menu: what it hangs from, and
//! the rows of the panel it hands the renderer.

use crate::app::{MenuAnchor, PopupState};

use super::test_app::TestApp;

impl TestApp {
    /// What the open menu hangs from; None with no menu open.
    pub(super) fn menu_anchor(&self) -> Option<MenuAnchor> {
        match &self.app.overlays.popup {
            PopupState::Menu(open) => Some(open.anchor),
            _ => None,
        }
    }

    /// The open menu's rows, label and hint, as the panel it hands the
    /// renderer has them.
    pub(super) fn menu_rows(&self) -> Vec<(String, String)> {
        let PopupState::Menu(open) = &self.app.overlays.popup else {
            panic!("no menu is open");
        };
        let panel = self
            .app
            .menu_panel(open)
            .expect("the menu hangs from something");
        let rows = panel.sections.iter().flat_map(|section| &section.rows);
        rows.map(|row| (row.label.clone(), row.hint.clone()))
            .collect()
    }
}
