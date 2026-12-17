//! The menu under the sidebar's plus: what it offers, which row is
//! selected, and the panel that shows it. Pure, as the palette is:
//! `app/overlays/plus_menu.rs` opens it and takes its keys.

use flux_renderer::{OverlayPanel, OverlayRow, OverlaySection};

use crate::keys::{Action, Keymap};

/// The menu under the sidebar's plus: which row is selected, the
/// first when it opens. It hangs from wherever the plus is drawn,
/// asked each time the panel is made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PlusMenu {
    selected: usize,
}

impl PlusMenu {
    /// The row of the last thing it offers.
    const fn last() -> usize {
        Action::PLUS.len() - 1
    }

    /// Move the selection, stopping at both ends.
    pub(crate) fn step(&mut self, by: i32) {
        self.selected = super::moved(self.selected, by, Self::last());
    }

    /// The selected row.
    pub(crate) const fn selected(self) -> usize {
        self.selected
    }

    /// Select row `row`, and say its action. A row the menu does not
    /// have is refused: it is a bug, logged; the selection stays, and
    /// there is no action.
    pub(crate) fn select(&mut self, row: usize) -> Option<Action> {
        let Some(action) = Action::PLUS.get(row).copied() else {
            let selected = self.selected;
            log::error!("the plus's menu has no row {row}: row {selected} stays selected");
            return None;
        };
        self.selected = row;
        Some(action)
    }

    /// The panel: a row for each of [`Action::PLUS`], its label the
    /// action's and its chord written as the palette writes it ("—"
    /// for none), let down from `at`, in pixels.
    pub(crate) fn panel(self, keymap: &Keymap, at: (u32, u32)) -> OverlayPanel {
        let rows = Action::PLUS
            .iter()
            .map(|action| OverlayRow {
                label: action.info().label.into(),
                hint: super::hint(keymap, *action),
            })
            .collect();
        OverlayPanel {
            title: String::new(),
            query: None,
            sections: vec![OverlaySection {
                heading: None,
                rows,
            }],
            selected: Some(self.selected),
            columns: 1,
            footer: String::new(),
            min_column_cells: 0,
            clear_backdrop: true,
            menu_at: Some(at),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels_and_hints(panel: &OverlayPanel) -> Vec<(String, String)> {
        panel.sections[0]
            .rows
            .iter()
            .map(|row| (row.label.clone(), row.hint.clone()))
            .collect()
    }

    #[test]
    fn it_offers_a_tab_then_a_group_with_their_chords() {
        let keymap = Keymap::defaults();
        let panel = PlusMenu::default().panel(&keymap, (10, 20));
        let want: Vec<(String, String)> = [Action::NewTab, Action::NewGroup]
            .iter()
            .map(|action| {
                let chord = keymap.chord_label(*action).unwrap();
                (action.info().label.to_string(), chord)
            })
            .collect();
        assert_eq!(labels_and_hints(&panel), want);
        assert_eq!(want[0].0, "New tab");
        assert_eq!(panel.menu_at, Some((10, 20)));
        assert_eq!(panel.selected, Some(0));
        assert!(panel.title.is_empty() && panel.query.is_none());
    }

    #[test]
    fn an_unbound_action_shows_a_dash() {
        let unbound = [("new_tab".to_string(), String::new())];
        let keymap = Keymap::defaults().with_overrides(&unbound.into_iter().collect());
        let panel = PlusMenu::default().panel(&keymap, (0, 0));
        assert_eq!(labels_and_hints(&panel)[0].1, "—");
    }

    #[test]
    fn the_selection_stops_at_both_ends() {
        let mut menu = PlusMenu::default();
        menu.step(-1);
        assert_eq!(menu.selected(), 0);
        menu.step(1);
        assert_eq!(menu.selected(), 1);
        menu.step(1);
        assert_eq!(menu.selected(), 1);
        menu.step(-5);
        assert_eq!(menu.selected(), 0);
    }

    /// A row the menu has is selected and says its action. One it does
    /// not have is refused, with an error logged: the selection stays.
    /// Fails on a select that clamps to the last row.
    #[test]
    fn a_row_it_does_not_have_is_refused_and_the_selection_stays() {
        let mut menu = PlusMenu::default();
        assert_eq!(menu.select(1), Some(Action::NewGroup));
        assert_eq!(menu.select(0), Some(Action::NewTab));
        let (picked, log) = flux_testlog::logged(|| menu.select(2));
        assert_eq!(picked, None);
        assert_eq!(menu.selected(), 0, "the selection stays");
        let errors = flux_testlog::at(&log, log::Level::Error);
        assert_eq!(
            errors,
            ["the plus's menu has no row 2: row 0 stays selected"]
        );
    }
}
