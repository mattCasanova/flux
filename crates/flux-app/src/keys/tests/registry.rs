//! The table of actions, and the spelling of chords.

use super::*;

/// The table is the only declaration, so its rows must be sane:
/// unique config names in the documented shape, non-empty labels.
#[test]
fn registry_rows_are_unique_and_well_formed() {
    let mut names = std::collections::HashSet::new();
    let mut labels = std::collections::HashSet::new();
    for action in Action::ALL {
        let info = action.info();
        assert!(names.insert(info.name), "duplicate name {}", info.name);
        assert!(labels.insert(info.label), "duplicate label {}", info.label);
        assert!(
            info.name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            "{} is not snake_case",
            info.name
        );
        assert!(!info.label.is_empty() && !info.category.label().is_empty());
        assert_eq!(Action::from_name(info.name), Some(*action), "round trip");
    }
    for rejected in [
        "tab_0", "tab_10", "Tab_1", "tab_", "tab_-1", " tab_1", "tab_1 ", "tab_ 1", "nope", "",
    ] {
        assert_eq!(Action::from_name(rejected), None, "{rejected:?}");
    }
}

/// `tab_1` to `tab_9` are actions no more: each is said to have given
/// its key to the group of its number, read as a number as it always
/// was (`tab_01`). Nothing else is.
#[test]
fn the_go_to_tab_names_are_replaced_by_the_groups() {
    for (n, group) in Action::GROUPS.into_iter().enumerate() {
        let name = format!("tab_{}", n + 1);
        assert_eq!(Action::from_name(&name), None, "{name}");
        assert_eq!(Action::replacing(&name), Some(group), "{name}");
    }
    for (lenient, group) in [("tab_01", Action::Group1), ("tab_009", Action::Group9)] {
        assert_eq!(Action::replacing(lenient), Some(group), "{lenient:?}");
    }
    for other in ["tab_0", "tab_10", "group_1", "new_tab", "tab_", "nope", ""] {
        assert_eq!(Action::replacing(other), None, "{other:?}");
    }
}

/// A `[keys]` that still binds `tab_2`, or unbinds `tab_1`, changes
/// nothing (`group_1` keeps its key), and the log says why, naming the
/// action that has the key now; the same is gathered for the screen.
/// A name that never was is only unknown, and so are the names the
/// moves up and down had before, which no release read.
#[test]
fn a_go_to_tab_name_in_keys_is_said_to_be_replaced_and_ignored() {
    let overrides = HashMap::from([
        ("tab_1".to_string(), String::new()),
        ("tab_2".to_string(), "ctrl+2".to_string()),
        ("nope".to_string(), "ctrl+3".to_string()),
        ("move_tab_next_group".to_string(), "ctrl+alt+n".to_string()),
        ("move_tab_prev_group".to_string(), String::new()),
    ]);
    let (map, log) = flux_testlog::logged(|| Keymap::defaults().with_overrides(&overrides));
    let said =
        |n: usize| format!("[keys] tab_{n} is no longer an action: its key goes to group_{n} now");
    assert_eq!(
        flux_testlog::at(&log, log::Level::Warn),
        [
            "[keys] unknown action \"move_tab_next_group\"; ignoring".to_string(),
            "[keys] unknown action \"move_tab_prev_group\"; ignoring".to_string(),
            "[keys] unknown action \"nope\"; ignoring".to_string(),
            format!("{}; ignoring", said(1)),
            format!("{}; ignoring", said(2)),
        ]
    );
    let defaults = Keymap::defaults();
    for action in Action::ALL {
        assert_eq!(
            map.chord_of(*action),
            defaults.chord_of(*action),
            "{action:?}"
        );
    }
    assert_eq!(retired_in(&overrides), [said(1), said(2)]);
}

/// `GROUPS` is a second hand-kept list; pin it to the table.
#[test]
fn groups_list_matches_the_registry_names() {
    for (i, group) in Action::GROUPS.into_iter().enumerate() {
        assert_eq!(group.info().name, format!("group_{}", i + 1));
    }
    let digit_rows = Action::ALL
        .iter()
        .filter(|a| a.info().name.starts_with("group_"))
        .count();
    assert_eq!(digit_rows, Action::GROUPS.len());
}

/// `run_action` hands each action on as its category's own, to the
/// one function that runs that category. `area` puts every action
/// under the category the table lists it in, and the category's own
/// action turns back into the same action: none is handed on as
/// another, and none twice.
#[test]
fn each_action_is_handed_on_as_itself_under_its_own_category() {
    for action in Action::ALL {
        let (category, back) = match action.area() {
            Area::Tabs(own) => (Category::Tabs, Action::from(own)),
            Area::Groups(own) => (Category::Groups, Action::from(own)),
            Area::Panes(own) => (Category::Panes, Action::from(own)),
            Area::Blocks(own) => (Category::Blocks, Action::from(own)),
            Area::Edit(own) => (Category::Edit, Action::from(own)),
            Area::Scroll(own) => (Category::Scroll, Action::from(own)),
            Area::View(own) => (Category::View, Action::from(own)),
        };
        assert_eq!(category, action.info().category, "{action:?}");
        assert_eq!(back, *action, "{action:?}");
    }
}

/// Every action's name in `[keys]`.
const NAMES: [&str; 54] = [
    "new_tab",
    "close_tab",
    "next_tab",
    "prev_tab",
    "rename_tab",
    "new_group",
    "next_group",
    "prev_group",
    "move_tab_up",
    "move_tab_down",
    "rename_group",
    "group_1",
    "group_2",
    "group_3",
    "group_4",
    "group_5",
    "group_6",
    "group_7",
    "group_8",
    "group_9",
    "find",
    "copy",
    "copy_block_output",
    "clear_pane",
    "rerun_block",
    "paste",
    "undo",
    "redo",
    "scroll_line_up",
    "scroll_line_down",
    "scroll_page_up",
    "scroll_page_down",
    "prev_block",
    "next_block",
    "split_right",
    "split_down",
    "close_pane",
    "zoom_pane",
    "focus_pane_left",
    "focus_pane_right",
    "focus_pane_up",
    "focus_pane_down",
    "toggle_sidebar",
    "sidebar_rail",
    "show_changes",
    "command_palette",
    "show_shortcuts",
    "font_bigger",
    "font_smaller",
    "font_reset",
    "open_settings",
    "open_config",
    "pick_theme",
    "quit",
];

/// Show changes is the sibling tier's D on each platform, and that
/// chord runs it: no other action has it.
#[test]
fn show_changes_is_bound_once_on_each_platform() {
    for (mac, chord) in [(true, "cmd+shift+d"), (false, "ctrl+alt+d")] {
        let map = Keymap::defaults_for(mac);
        assert_eq!(map.chord_of(Action::ShowChanges).as_deref(), Some(chord));
        let held = mods(mac, !mac, !mac, mac);
        assert_eq!(press(&map, "d", held), Some(Action::ShowChanges), "{chord}");
    }
}

/// The names users already have in `[keys]` must keep working.
#[test]
fn config_names_are_stable() {
    let expected = NAMES;
    for name in expected {
        assert!(Action::from_name(name).is_some(), "{name} vanished");
    }
    assert_eq!(Action::ALL.len(), expected.len(), "new action? add it here");
}

/// Routing must match what shipped before the registry: which
/// actions fire ahead of popups and which survive raw mode.
#[test]
fn scopes_match_the_shipped_routing() {
    use Action::*;
    let prompt_only = [
        Undo,
        Redo,
        ScrollLineUp,
        ScrollLineDown,
        ScrollPageUp,
        ScrollPageDown,
        PrevBlock,
        NextBlock,
        ClearPane,
        RerunBlock,
    ];
    let anywhere = [Copy, CopyBlockOutput, Paste];
    for action in Action::ALL {
        let (global, raw) = (action.is_global(), action.allowed_in_raw());
        if prompt_only.contains(action) {
            assert!(!global && !raw, "{action:?}");
        } else if anywhere.contains(action) {
            assert!(!global && raw, "{action:?}");
        } else {
            assert!(global && raw, "{action:?}");
        }
    }
}

#[test]
fn group_actions_map_to_their_digit() {
    assert_eq!(Action::Group1.group_index(), Some(0));
    assert_eq!(Action::Group9.group_index(), Some(8));
    assert_eq!(Action::NewGroup.group_index(), None);
}

/// What the cheat sheet prints must be what the config accepts.
#[test]
fn every_default_chord_round_trips_through_its_config_spelling() {
    for mac in [true, false] {
        let map = Keymap::defaults_for(mac);
        for action in Action::ALL {
            // One with no chord has nothing to spell (`binds_as_agreed`).
            let Some(chord) = map.chord_for(*action) else {
                continue;
            };
            let text = chord.to_config_string();
            assert_eq!(&Chord::parse(&text).unwrap(), chord, "{text}");
        }
    }
    for (_, config, _) in NAMED_KEYS {
        let chord = Chord::parse(&format!("ctrl+{config}")).unwrap();
        assert_eq!(chord.to_config_string(), format!("ctrl+{config}"));
    }
    for (alias, canonical) in [("return", "enter"), ("esc", "escape"), ("del", "delete")] {
        assert_eq!(
            Chord::parse(alias).unwrap(),
            Chord::parse(canonical).unwrap()
        );
    }
}

#[test]
fn chord_labels_read_like_key_caps() {
    let cmd = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Super"
    };
    let label = |text: &str| Chord::parse(text).unwrap().to_label();
    assert_eq!(label("cmd+shift+up"), format!("{cmd}+Shift+Up"));
    assert_eq!(label("ctrl+alt+p"), "Ctrl+Alt+P");
    assert_eq!(label("pageup"), "PageUp");
    assert_eq!(label("cmd+/"), format!("{cmd}+/"));
    assert_eq!(label("alt+space"), "Alt+Space");
    assert_eq!(label("escape"), "Esc");
}

#[test]
fn parses_chords_in_any_order_and_case() {
    let a = Chord::parse("Cmd+Shift+Z").unwrap();
    let b = Chord::parse("shift+cmd+z").unwrap();
    assert_eq!(a, b);
    assert!(a.cmd && a.shift && !a.ctrl);
    assert_eq!(a.key, KeySpec::Char('z'));
    assert_eq!(
        Chord::parse("pageup").unwrap().key,
        KeySpec::Named(NamedKey::PageUp)
    );
    assert_eq!(Chord::parse("cmd++").unwrap().key, KeySpec::Char('+'));
    assert_eq!(
        Chord::parse("cmd+").unwrap_err(),
        "empty token in chord \"cmd+\""
    );
    assert!(Chord::parse("cmd+bogus").unwrap_err().contains("bogus"));
    assert_eq!(
        Chord::parse("cmd+a+b").unwrap_err(),
        "chord \"cmd+a+b\" has two keys"
    );
}
