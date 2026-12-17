//! The default layout of each platform, and what `[keys]` does to it.

use super::*;

/// Every action's default chord on a Mac, as agreed.
const MAC: &[(&str, &str)] = &[
    ("new_tab", "cmd+t"),
    ("close_tab", "cmd+shift+w"),
    ("next_tab", "cmd+]"),
    ("prev_tab", "cmd+["),
    ("tab_1", "cmd+1"),
    ("tab_2", "cmd+2"),
    ("tab_3", "cmd+3"),
    ("tab_4", "cmd+4"),
    ("tab_5", "cmd+5"),
    ("tab_6", "cmd+6"),
    ("tab_7", "cmd+7"),
    ("tab_8", "cmd+8"),
    ("tab_9", "cmd+9"),
    ("new_group", "cmd+shift+t"),
    ("next_group", "cmd+shift+]"),
    ("prev_group", "cmd+shift+["),
    ("move_tab_next_group", "cmd+shift+right"),
    ("move_tab_prev_group", "cmd+shift+left"),
    ("group_1", "cmd+shift+1"),
    ("group_2", "cmd+shift+2"),
    ("group_3", "cmd+shift+3"),
    ("group_4", "cmd+shift+4"),
    ("group_5", "cmd+shift+5"),
    ("group_6", "cmd+shift+6"),
    ("group_7", "cmd+shift+7"),
    ("group_8", "cmd+shift+8"),
    ("group_9", "cmd+shift+9"),
    ("split_right", "cmd+enter"),
    ("split_down", "cmd+shift+enter"),
    ("close_pane", "cmd+w"),
    ("zoom_pane", "cmd+shift+m"),
    ("focus_pane_left", "cmd+left"),
    ("focus_pane_right", "cmd+right"),
    ("focus_pane_up", "cmd+up"),
    ("focus_pane_down", "cmd+down"),
    ("prev_block", "cmd+shift+up"),
    ("next_block", "cmd+shift+down"),
    ("copy_block_output", "cmd+shift+c"),
    ("clear_pane", "cmd+k"),
    ("copy", "cmd+c"),
    ("paste", "cmd+v"),
    ("undo", "cmd+z"),
    ("redo", "cmd+shift+z"),
    ("find", "cmd+f"),
    ("scroll_line_up", "alt+up"),
    ("scroll_line_down", "alt+down"),
    ("scroll_page_up", "pageup"),
    ("scroll_page_down", "pagedown"),
    ("toggle_sidebar", "cmd+b"),
    ("sidebar_rail", "cmd+shift+b"),
    ("command_palette", "cmd+shift+p"),
    ("show_shortcuts", "cmd+/"),
    ("font_bigger", "cmd+="),
    ("font_smaller", "cmd+-"),
    ("font_reset", "cmd+0"),
    ("open_settings", "cmd+,"),
    ("open_config", "cmd+shift+,"),
    ("pick_theme", "cmd+shift+k"),
    ("quit", "cmd+q"),
];

/// Every action's default chord on Linux, as agreed.
const LINUX: &[(&str, &str)] = &[
    ("new_tab", "ctrl+shift+t"),
    ("close_tab", "ctrl+alt+w"),
    ("next_tab", "ctrl+pagedown"),
    ("prev_tab", "ctrl+pageup"),
    ("tab_1", "alt+1"),
    ("tab_2", "alt+2"),
    ("tab_3", "alt+3"),
    ("tab_4", "alt+4"),
    ("tab_5", "alt+5"),
    ("tab_6", "alt+6"),
    ("tab_7", "alt+7"),
    ("tab_8", "alt+8"),
    ("tab_9", "alt+9"),
    ("new_group", "ctrl+alt+t"),
    ("next_group", "ctrl+alt+]"),
    ("prev_group", "ctrl+alt+["),
    ("move_tab_next_group", "ctrl+alt+right"),
    ("move_tab_prev_group", "ctrl+alt+left"),
    ("group_1", "ctrl+alt+1"),
    ("group_2", "ctrl+alt+2"),
    ("group_3", "ctrl+alt+3"),
    ("group_4", "ctrl+alt+4"),
    ("group_5", "ctrl+alt+5"),
    ("group_6", "ctrl+alt+6"),
    ("group_7", "ctrl+alt+7"),
    ("group_8", "ctrl+alt+8"),
    ("group_9", "ctrl+alt+9"),
    ("split_right", "ctrl+shift+enter"),
    ("split_down", "ctrl+alt+enter"),
    ("close_pane", "ctrl+shift+w"),
    ("zoom_pane", "ctrl+alt+m"),
    ("focus_pane_left", "ctrl+shift+left"),
    ("focus_pane_right", "ctrl+shift+right"),
    ("focus_pane_up", "ctrl+shift+up"),
    ("focus_pane_down", "ctrl+shift+down"),
    ("prev_block", "ctrl+alt+up"),
    ("next_block", "ctrl+alt+down"),
    ("copy_block_output", "ctrl+alt+c"),
    ("clear_pane", "ctrl+shift+k"),
    ("copy", "ctrl+shift+c"),
    ("paste", "ctrl+shift+v"),
    ("undo", "ctrl+z"),
    ("redo", "ctrl+shift+z"),
    ("find", "ctrl+shift+f"),
    ("scroll_line_up", "alt+up"),
    ("scroll_line_down", "alt+down"),
    ("scroll_page_up", "pageup"),
    ("scroll_page_down", "pagedown"),
    ("toggle_sidebar", "ctrl+shift+b"),
    ("sidebar_rail", "ctrl+alt+b"),
    ("command_palette", "ctrl+alt+p"),
    ("show_shortcuts", "ctrl+shift+/"),
    ("font_bigger", "ctrl+="),
    ("font_smaller", "ctrl+-"),
    ("font_reset", "ctrl+0"),
    ("open_settings", "ctrl+,"),
    ("open_config", "ctrl+alt+,"),
    ("pick_theme", "ctrl+alt+k"),
    ("quit", "ctrl+shift+q"),
];

/// The keymap pass, pinned: both layouts, every action. A change
/// here is a change to muscle memory — make it on purpose, and
/// update `resources/default-config.toml` and the README with it.
#[test]
fn default_layout_on_a_mac_is_the_agreed_one() {
    assert_eq!(layout(true), agreed(MAC));
}

/// As above, for Linux.
#[test]
fn default_layout_on_linux_is_the_agreed_one() {
    assert_eq!(layout(false), agreed(LINUX));
}

/// The generated config promises ten lines that restore the
/// pre-0.5 macOS layout. Read them out of the file itself and hold
/// it to that.
#[test]
fn restore_lines_in_the_default_config_bring_back_the_old_mac_layout() {
    let config = include_str!("../../../../../resources/default-config.toml");
    let (_, tail) = config
        .split_once("# Liked the pre-0.5 layout?")
        .expect("restore block is in the default config");
    let overrides: HashMap<String, String> = tail
        .lines()
        .filter_map(|line| line.strip_prefix("# ")?.split_once(" = "))
        .map(|(name, chord)| (name.to_string(), chord.trim_matches('"').to_string()))
        .collect();
    assert_eq!(overrides.len(), 10, "{overrides:?}");

    let restored = Keymap::defaults_for(true).with_overrides(&overrides);
    let old = [
        ("split_right", "cmd+d"),
        ("split_down", "cmd+shift+d"),
        ("close_tab", "cmd+w"),
        ("close_pane", "cmd+shift+w"),
        ("focus_pane_left", "cmd+alt+left"),
        ("focus_pane_right", "cmd+alt+right"),
        ("focus_pane_up", "cmd+alt+up"),
        ("focus_pane_down", "cmd+alt+down"),
        ("prev_block", "cmd+up"),
        ("next_block", "cmd+down"),
    ];
    for (name, chord) in old {
        let action = Action::from_name(name).unwrap();
        assert_eq!(restored.chord_of(action).as_deref(), Some(chord), "{name}");
    }
    // Nothing was left unbound by a swapped pair, and everything
    // the lines do not mention kept its default.
    let now = Keymap::defaults_for(true);
    for action in Action::ALL {
        let name = action.info().name;
        assert!(
            restored.chord_of(*action).is_some(),
            "{name} lost its chord"
        );
        if !old.iter().any(|(n, _)| *n == name) {
            assert_eq!(restored.chord_of(*action), now.chord_of(*action), "{name}");
        }
    }
}

/// Both platform layouts, checked on any host: every action bound,
/// and `bind` panics on a collision (which is what Linux CI hit —
/// ctrl+shift+c doubled as copy AND `copy_block_output`).
#[test]
fn defaults_have_no_collisions_on_either_platform() {
    assert!(Keymap::defaults_for(true).all_actions_bound(), "macOS");
    assert!(Keymap::defaults_for(false).all_actions_bound(), "Linux");
}

#[test]
fn defaults_bind_every_action_and_resolve_events() {
    let map = Keymap::defaults();
    assert!(map.all_actions_bound());
    let primary = mods(
        cfg!(target_os = "macos"),
        !cfg!(target_os = "macos"),
        false,
        !cfg!(target_os = "macos"),
    );
    assert_eq!(press(&map, "t", primary), Some(Action::NewTab));
    // Shift+Cmd+T is NOT new_tab — modifiers match exactly. It is
    // the sibling chord, a new group.
    let mut plus_shift = primary;
    plus_shift |= ModifiersState::SHIFT;
    if cfg!(target_os = "macos") {
        assert_eq!(press(&map, "t", plus_shift), Some(Action::NewGroup));
    }
    assert_eq!(
        map.action_for(
            &Key::Named(NamedKey::PageUp),
            &Key::Named(NamedKey::PageUp),
            ModifiersState::empty()
        ),
        Some(Action::ScrollPageUp)
    );
}

#[test]
fn overrides_rebind_unbind_and_ignore_garbage() {
    let mut o = HashMap::new();
    o.insert("find".to_string(), "ctrl+alt+f".to_string());
    o.insert("scroll_page_up".to_string(), String::new());
    o.insert("not_an_action".to_string(), "cmd+q".to_string());
    o.insert("undo".to_string(), "cmd+".to_string()); // unparsable
    let map = Keymap::defaults().with_overrides(&o);
    assert_eq!(
        press(&map, "f", mods(false, true, true, false)),
        Some(Action::Find)
    );
    assert_eq!(map.chord_of(Action::ScrollPageUp), None, "unbound");
    assert!(
        map.chord_of(Action::Undo).is_some(),
        "bad chord keeps default"
    );
    // The old find chord is gone.
    let primary = mods(
        cfg!(target_os = "macos"),
        !cfg!(target_os = "macos"),
        false,
        !cfg!(target_os = "macos"),
    );
    assert_eq!(press(&map, "f", primary), None);
}

/// When two `[keys]` entries claim one chord, the later action name
/// takes it, whatever order the table's hash map hands them over
/// in. Each map built here hashes with its own seed, so a keymap
/// that followed the map's order would give some of them another
/// answer.
#[test]
fn a_chord_claimed_twice_goes_to_the_later_name_on_every_run() {
    for run in 0..64 {
        let map = mac_with(&[
            ("copy", "ctrl+alt+k"),
            ("paste", "ctrl+alt+k"),
            ("find", "ctrl+alt+k"),
        ]);
        assert_eq!(
            press(&map, "k", mods(false, true, true, false)),
            Some(Action::Paste),
            "run {run}"
        );
        assert_eq!(map.chord_of(Action::Paste).as_deref(), Some("ctrl+alt+k"));
        assert_eq!(map.chord_of(Action::Copy), None, "run {run}");
        assert_eq!(map.chord_of(Action::Find), None, "run {run}");
    }
}
