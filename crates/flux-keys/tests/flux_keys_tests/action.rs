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
    let names = [
        (Action::NewTab, "new_tab"),
        (Action::CloseTab, "close_tab"),
        (Action::NextTab, "next_tab"),
        (Action::PrevTab, "prev_tab"),
        (Action::SplitRight, "split_right"),
        (Action::SplitDown, "split_down"),
        (Action::ClosePane, "close_pane"),
        (Action::FocusPaneLeft, "focus_pane_left"),
        (Action::FocusPaneRight, "focus_pane_right"),
        (Action::FocusPaneUp, "focus_pane_up"),
        (Action::FocusPaneDown, "focus_pane_down"),
        (Action::Undo, "undo"),
        (Action::Redo, "redo"),
        (Action::Cut, "cut"),
        (Action::Copy, "copy"),
        (Action::Paste, "paste"),
        (Action::CommandPalette, "command_palette"),
        (Action::ShowShortcuts, "show_shortcuts"),
        (Action::ToggleSidebar, "toggle_sidebar"),
        (Action::SidebarRail, "sidebar_rail"),
        (Action::ToggleFooter, "toggle_footer"),
        (Action::PickTheme, "pick_theme"),
        (Action::OpenSettings, "open_settings"),
        (Action::Quit, "quit"),
        (Action::ScrollLineUp, "scroll_line_up"),
        (Action::ScrollLineDown, "scroll_line_down"),
        (Action::ScrollPageUp, "scroll_page_up"),
        (Action::ScrollPageDown, "scroll_page_down"),
        (Action::PrevBlock, "prev_block"),
        (Action::NextBlock, "next_block"),
        (Action::CopyBlockOutput, "copy_block_output"),
        (Action::RerunBlock, "rerun_block"),
        (Action::ClearPane, "clear_pane"),
        (Action::Tab1, "tab_1"),
        (Action::Tab2, "tab_2"),
        (Action::Tab3, "tab_3"),
        (Action::Tab4, "tab_4"),
        (Action::Tab5, "tab_5"),
        (Action::Tab6, "tab_6"),
        (Action::Tab7, "tab_7"),
        (Action::Tab8, "tab_8"),
        (Action::LastTab, "last_tab"),
        (Action::ZoomPane, "zoom_pane"),
        (Action::FontBigger, "font_bigger"),
        (Action::FontSmaller, "font_smaller"),
        (Action::FontReset, "font_reset"),
    ];
    for (action, name) in names {
        assert_eq!(action.name(), name);
    }
    assert_eq!(
        Action::ALL.len(),
        names.len(),
        "a new action? add its name here"
    );
}

#[test]
fn paste_is_named_labeled_and_grouped_as_the_old_flux_had_it() {
    let info = Action::Paste.info();
    assert_eq!(info.name, "paste");
    assert_eq!(info.label, "Paste");
    assert_eq!(info.category, Category::Edit);
    assert_eq!(Category::Edit.label(), "Edit");
}

#[test]
fn each_numbered_tab_has_the_place_its_name_says_and_no_other_action_has_one() {
    let numbered: Vec<(Action, usize)> = Action::ALL
        .iter()
        .filter_map(|action| Some((*action, action.numbered_tab()?)))
        .collect();
    assert_eq!(
        numbered,
        [
            (Action::Tab1, 0),
            (Action::Tab2, 1),
            (Action::Tab3, 2),
            (Action::Tab4, 3),
            (Action::Tab5, 4),
            (Action::Tab6, 5),
            (Action::Tab7, 6),
            (Action::Tab8, 7),
        ]
    );
    for (action, place) in numbered {
        assert_eq!(action.name(), format!("tab_{}", place + 1));
    }
    assert_eq!(Action::LastTab.numbered_tab(), None, "it has no number");
}
