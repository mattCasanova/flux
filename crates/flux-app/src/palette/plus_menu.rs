//! What the menu under the sidebar's plus offers. The menu itself is
//! the general one (`menu.rs`); `app/overlays/plus_menu.rs` opens it
//! from the plus.

use super::menu::{Menu, MenuRow, MenuSection};
use crate::keys::Action;

/// The plus's menu: a row for each of [`Action::PLUS`], its label the
/// action's and its chord on the right, the first row lit. None only
/// if that list were empty.
pub(crate) fn plus_menu() -> Option<Menu> {
    Menu::new(vec![MenuSection {
        heading: None,
        rows: Action::PLUS.into_iter().map(MenuRow::action).collect(),
    }])
}

#[cfg(test)]
mod tests {
    use flux_renderer::OverlayPanel;

    use super::*;
    use crate::keys::Keymap;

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
        let panel = plus_menu().unwrap().panel(&keymap, (10, 20));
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
        let panel = plus_menu().unwrap().panel(&keymap, (0, 0));
        assert_eq!(labels_and_hints(&panel)[0].1, "—");
    }
}
