//! The default layout of each platform, and what `[keys]` does to it.

use super::*;

/// Every action's default chord on a Mac, as agreed.
const MAC: &[(&str, &str)] = &[
    ("new_tab", "cmd+t"),
    ("close_tab", "cmd+shift+w"),
    ("next_tab", "cmd+]"),
    ("prev_tab", "cmd+["),
    ("new_group", "cmd+shift+t"),
    ("next_group", "cmd+shift+]"),
    ("prev_group", "cmd+shift+["),
    ("move_tab_up", "cmd+alt+up"),
    ("move_tab_down", "cmd+alt+down"),
    ("group_1", "cmd+1"),
    ("group_2", "cmd+2"),
    ("group_3", "cmd+3"),
    ("group_4", "cmd+4"),
    ("group_5", "cmd+5"),
    ("group_6", "cmd+6"),
    ("group_7", "cmd+7"),
    ("group_8", "cmd+8"),
    ("group_9", "cmd+9"),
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
    ("rerun_block", "cmd+r"),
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
    ("show_changes", "cmd+shift+d"),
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
    ("new_group", "ctrl+alt+t"),
    ("next_group", "ctrl+alt+]"),
    ("prev_group", "ctrl+alt+["),
    ("move_tab_up", "ctrl+shift+pageup"),
    ("move_tab_down", "ctrl+shift+pagedown"),
    ("group_1", "alt+1"),
    ("group_2", "alt+2"),
    ("group_3", "alt+3"),
    ("group_4", "alt+4"),
    ("group_5", "alt+5"),
    ("group_6", "alt+6"),
    ("group_7", "alt+7"),
    ("group_8", "alt+8"),
    ("group_9", "alt+9"),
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
    ("rerun_block", "ctrl+shift+r"),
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
    ("show_changes", "ctrl+alt+d"),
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

/// The shipped config's `[keys]` table, cut where the restore block
/// starts: the commented defaults above, the restore lines below.
fn documented_and_restore_lines() -> (&'static str, &'static str) {
    let config = include_str!("../../../../../resources/default-config.toml");
    let (_, keys) = config.split_once("\n[keys]\n").expect("a [keys] table");
    keys.split_once("# Liked the pre-0.5 layout?")
        .expect("restore block is in the default config")
}

/// Each commented `# name = "chord"  # note` line of `text`: the
/// name, the chord, and the note (empty when there is none).
fn commented_lines(text: &str) -> impl Iterator<Item = (&str, &str, &str)> {
    text.lines().filter_map(|line| {
        let (name, rest) = line.strip_prefix("# ")?.split_once(" = ")?;
        let (chord, note) = rest.split_once(" # ").unwrap_or((rest, ""));
        Some((name.trim(), chord.trim().trim_matches('"'), note))
    })
}

/// The commented default lines for the moves up and down show the
/// chords each platform has: the macOS chord, and the Linux one in
/// the line's note.
#[test]
fn the_config_shows_each_move_with_the_chords_it_has() {
    let (documented, _) = documented_and_restore_lines();
    for action in [Action::MoveTabUp, Action::MoveTabDown] {
        let name = action.info().name;
        let mut lines = commented_lines(documented).filter(|(line, ..)| *line == name);
        let (_, mac, note) = lines.next().expect(name);
        assert!(lines.next().is_none(), "{name} is shown twice");
        let linux = note.split_once("Linux: ").map(|(_, chord)| chord.trim());
        let has = |mac| Keymap::defaults_for(mac).chord_of(action);
        assert_eq!(has(true).as_deref(), Some(mac), "{name}");
        assert_eq!(has(false).as_deref(), linux, "{name} on Linux");
    }
}

/// The generated config promises thirteen lines that restore the
/// pre-0.5 macOS layout. Read them out of the file itself and hold
/// it to that. Two of them give the moves up and down the list the
/// chords the old block keys leave free, as the panes take theirs;
/// one gives Show changes the chord split down leaves free, as split
/// down takes its Cmd+Shift+D.
#[test]
fn restore_lines_in_the_default_config_bring_back_the_old_mac_layout() {
    let (_, tail) = documented_and_restore_lines();
    let overrides: HashMap<String, String> = commented_lines(tail)
        .map(|(name, chord, _)| (name.to_string(), chord.to_string()))
        .collect();
    assert_eq!(overrides.len(), 13, "{overrides:?}");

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
        ("move_tab_up", "cmd+shift+up"),
        ("move_tab_down", "cmd+shift+down"),
        ("show_changes", "cmd+shift+enter"),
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
        assert_eq!(
            restored.chord_of(*action).is_some(),
            !NO_DEFAULT_CHORD.contains(action),
            "{name} lost its chord, or has one it should not"
        );
        if !old.iter().any(|(n, _)| *n == name) {
            assert_eq!(restored.chord_of(*action), now.chord_of(*action), "{name}");
        }
    }
}

/// Both platform layouts, checked on any host: every action bound
/// but those on `NO_DEFAULT_CHORD`, and `bind` panics on a collision (which is what Linux CI hit —
/// ctrl+shift+c doubled as copy AND `copy_block_output`).
#[test]
fn defaults_have_no_collisions_on_either_platform() {
    assert!(Keymap::defaults_for(true).binds_as_agreed(), "macOS");
    assert!(Keymap::defaults_for(false).binds_as_agreed(), "Linux");
}

#[test]
fn defaults_bind_every_action_and_resolve_events() {
    let map = Keymap::defaults();
    assert!(map.binds_as_agreed());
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
