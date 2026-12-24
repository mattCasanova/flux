use std::collections::HashSet;

use flux_keys::{Action, Category};

#[test]
fn every_action_has_its_own_name_and_label() {
    let mut names = HashSet::new();
    let mut labels = HashSet::new();
    for action in Action::ALL {
        let info = action.info();
        assert!(names.insert(info.name), "two actions are {}", info.name);
        assert!(labels.insert(info.label), "two actions are {}", info.label);
        assert!(!info.label.is_empty() && !info.category.label().is_empty());
    }
}

#[test]
fn names_are_snake_case_as_the_settings_file_spells_them() {
    for action in Action::ALL {
        let name = action.name();
        assert!(
            name.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            "{name}"
        );
    }
}

#[test]
fn an_action_is_found_by_its_name_and_nothing_else_is() {
    for action in Action::ALL {
        assert_eq!(Action::from_name(action.name()), Some(*action));
    }
    for unknown in ["", "nope", "Close_pane", " close_pane", "close_pane "] {
        assert_eq!(Action::from_name(unknown), None, "{unknown:?}");
    }
}

// A name in someone's settings file must keep meaning what it did.
#[test]
fn the_names_stay_as_the_old_flux_spelled_them() {
    assert_eq!(Action::NewTab.name(), "new_tab");
    assert_eq!(Action::CloseTab.name(), "close_tab");
    assert_eq!(Action::NextTab.name(), "next_tab");
    assert_eq!(Action::PrevTab.name(), "prev_tab");
    assert_eq!(Action::SplitRight.name(), "split_right");
    assert_eq!(Action::SplitDown.name(), "split_down");
    assert_eq!(Action::ClosePane.name(), "close_pane");
    assert_eq!(Action::FocusPaneLeft.name(), "focus_pane_left");
    assert_eq!(Action::FocusPaneRight.name(), "focus_pane_right");
    assert_eq!(Action::FocusPaneUp.name(), "focus_pane_up");
    assert_eq!(Action::FocusPaneDown.name(), "focus_pane_down");
    assert_eq!(Action::ToggleSidebar.name(), "toggle_sidebar");
    assert_eq!(Action::Quit.name(), "quit");
    assert_eq!(Action::ALL.len(), 14, "a new action? add its name here");
}

#[test]
fn paste_is_named_labeled_and_grouped_as_the_old_flux_had_it() {
    let info = Action::Paste.info();
    assert_eq!(info.name, "paste");
    assert_eq!(info.label, "Paste");
    assert_eq!(info.category, Category::Edit);
    assert_eq!(Category::Edit.label(), "Edit");
}
