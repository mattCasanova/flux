//! Key presses as winit reports them, and the action each one runs.

use super::*;

/// Regression: Linux's primary tier is ctrl+shift, and winit hands
/// over the shifted symbol as the logical key. Every digit and
/// bracket default must still resolve.
#[test]
fn shifted_digit_and_punctuation_chords_resolve() {
    let linux = Keymap::defaults_for(false);
    let ctrl_shift = mods(false, true, false, true);
    // Shifted punctuation in the shipped Linux layout.
    assert_eq!(
        press_shifted(&linux, "?", "/", ctrl_shift),
        Some(Action::ShowShortcuts)
    );
    // And any the user binds: digits and brackets under Ctrl+Shift.
    let mut overrides = HashMap::new();
    for n in 1..=9 {
        overrides.insert(format!("group_{n}"), format!("ctrl+shift+{n}"));
    }
    overrides.insert("prev_tab".to_string(), "ctrl+shift+[".to_string());
    overrides.insert("next_tab".to_string(), "ctrl+shift+]".to_string());
    let linux = linux.with_overrides(&overrides);
    let symbols = ["!", "@", "#", "$", "%", "^", "&", "*", "("];
    for (i, typed) in symbols.iter().enumerate() {
        let n = i + 1;
        assert_eq!(
            press_shifted(&linux, typed, &n.to_string(), ctrl_shift),
            Some(Action::GROUPS[i]),
            "ctrl+shift+{n}"
        );
    }
    assert_eq!(
        press_shifted(&linux, "{", "[", ctrl_shift),
        Some(Action::PrevTab)
    );
    assert_eq!(
        press_shifted(&linux, "}", "]", ctrl_shift),
        Some(Action::NextTab)
    );
    // Shifted letters arrive uppercase and already worked.
    assert_eq!(
        press_shifted(&linux, "T", "t", ctrl_shift),
        Some(Action::NewTab)
    );
}

/// A config that names the shifted symbol itself keeps working.
#[test]
fn chord_written_with_the_shifted_symbol_still_matches() {
    let map = mac_with(&[("find", "cmd+shift+!")]);
    assert_eq!(
        press_shifted(&map, "!", "1", mods(true, false, false, true)),
        Some(Action::Find)
    );
}

/// "Cmd+=" and "Cmd++" (Shift held) both grow the text; rebinding
/// the action drops both.
#[test]
fn bigger_text_answers_to_both_spellings_of_plus() {
    for (mac, zoom) in [
        (true, mods(true, false, false, false)),
        (false, mods(false, true, false, false)),
    ] {
        let map = Keymap::defaults_for(mac);
        let mut shifted = zoom;
        shifted |= ModifiersState::SHIFT;
        assert_eq!(press(&map, "=", zoom), Some(Action::FontBigger));
        assert_eq!(
            press_shifted(&map, "+", "=", shifted),
            Some(Action::FontBigger)
        );
        assert_eq!(press(&map, "-", zoom), Some(Action::FontSmaller));
        assert_eq!(press(&map, "0", zoom), Some(Action::FontReset));

        // `+` as its own key: German and Nordic layouts, the numpad.
        assert_eq!(press(&map, "+", zoom), Some(Action::FontBigger));
        // The sheet names the first one.
        let named = map.chord_of(Action::FontBigger).unwrap();
        assert!(named.ends_with("+="), "{named}");

        let overrides = HashMap::from([("font_bigger".to_string(), "f5".to_string())]);
        let map = map.with_overrides(&overrides);
        assert_eq!(press(&map, "=", zoom), None);
        assert_eq!(press(&map, "+", zoom), None);
        assert_eq!(press_shifted(&map, "+", "=", shifted), None);
        assert_eq!(map.chord_of(Action::FontBigger).as_deref(), Some("f5"));
    }
}

/// The chord named for an action always fires that action, through
/// every kind of override: rebind, unbind, and taking another
/// action's chord (its only one, or one of several).
#[test]
fn the_named_chord_is_always_a_live_binding() {
    let check = |map: &Keymap| {
        for action in Action::ALL {
            if let Some(chord) = map.chord_for(*action) {
                assert_eq!(map.bindings.get(chord), Some(action), "{action:?}");
            }
            let bound = map.bindings.values().any(|a| a == action);
            assert_eq!(map.chord_for(*action).is_some(), bound, "{action:?}");
        }
    };
    let base = Keymap::defaults_for(true);
    check(&base);
    for overrides in [
        vec![("find", "ctrl+alt+f")],
        vec![("undo", "")],
        // Takes paste's only chord: paste is left unbound.
        vec![("find", "cmd+v")],
        // Takes the chord that names font_bigger: it has two left.
        vec![("find", "cmd+=")],
        vec![("font_bigger", "cmd+shift+up")],
    ] {
        let overrides: HashMap<String, String> = overrides
            .into_iter()
            .map(|(n, c)| (n.to_string(), c.to_string()))
            .collect();
        check(&base.clone().with_overrides(&overrides));
    }
    let stolen = base.with_overrides(&HashMap::from([("find".to_string(), "cmd+=".to_string())]));
    assert_eq!(
        stolen.chord_of(Action::FontBigger).as_deref(),
        Some("cmd++")
    );
    assert_eq!(
        press(&stolen, "+", mods(true, false, false, false)),
        Some(Action::FontBigger)
    );
}

/// Named-key defaults on a Mac, pressed as winit reports them.
#[test]
fn named_key_defaults_resolve_when_pressed_on_a_mac() {
    let named = press_named;
    let mac = Keymap::defaults_for(true);
    let cmd = mods(true, false, false, false);
    let cmd_shift = mods(true, false, false, true);
    assert_eq!(named(&mac, NamedKey::Enter, cmd), Some(Action::SplitRight));
    assert_eq!(
        named(&mac, NamedKey::Enter, cmd_shift),
        Some(Action::SplitDown)
    );
    assert_eq!(
        named(&mac, NamedKey::ArrowLeft, cmd),
        Some(Action::FocusPaneLeft)
    );
    assert_eq!(
        named(&mac, NamedKey::ArrowUp, cmd_shift),
        Some(Action::PrevBlock)
    );
    // Plain and Shift+Enter stay with the editor.
    assert_eq!(named(&mac, NamedKey::Enter, ModifiersState::empty()), None);
    assert_eq!(named(&mac, NamedKey::Enter, ModifiersState::SHIFT), None);
    assert_eq!(press(&mac, "w", cmd), Some(Action::ClosePane));
    assert_eq!(
        press_shifted(&mac, "W", "w", cmd_shift),
        Some(Action::CloseTab)
    );
}

/// Named-key and Alt+digit defaults on Linux, pressed as winit
/// reports them.
#[test]
fn named_key_and_digit_defaults_resolve_when_pressed_on_linux() {
    let named = press_named;
    let linux = Keymap::defaults_for(false);
    let ctrl = mods(false, true, false, false);
    let ctrl_shift = mods(false, true, false, true);
    let ctrl_alt = mods(false, true, true, false);
    let alt = mods(false, false, true, false);
    assert_eq!(
        named(&linux, NamedKey::Enter, ctrl_shift),
        Some(Action::SplitRight)
    );
    assert_eq!(
        named(&linux, NamedKey::Enter, ctrl_alt),
        Some(Action::SplitDown)
    );
    assert_eq!(
        named(&linux, NamedKey::ArrowDown, ctrl_shift),
        Some(Action::FocusPaneDown)
    );
    assert_eq!(
        named(&linux, NamedKey::ArrowDown, ctrl_alt),
        Some(Action::NextBlock)
    );
    assert_eq!(
        named(&linux, NamedKey::PageDown, ctrl),
        Some(Action::NextTab)
    );
    assert_eq!(named(&linux, NamedKey::PageUp, ctrl), Some(Action::PrevTab));
    assert_eq!(press(&linux, "3", alt), Some(Action::Group3));
    assert_eq!(press(&linux, "z", ctrl), Some(Action::Undo));
    // Plain Ctrl+C is the shell's.
    assert_eq!(press(&linux, "c", ctrl), None);
}

/// Linux reaches `ctrl+shift+/` as a typed `?`.
#[test]
fn shortcut_sheet_chord_resolves_on_both_layouts() {
    assert_eq!(
        press(
            &Keymap::defaults_for(true),
            "/",
            mods(true, false, false, false)
        ),
        Some(Action::ShowShortcuts)
    );
    assert_eq!(
        press_shifted(
            &Keymap::defaults_for(false),
            "?",
            "/",
            mods(false, true, false, true)
        ),
        Some(Action::ShowShortcuts)
    );
}

/// The spelling that matched before this fix keeps priority.
#[test]
fn typed_symbol_takes_priority_over_the_base_key() {
    let map = mac_with(&[("find", "cmd+shift+!"), ("new_tab", "cmd+shift+1")]);
    assert_eq!(
        press_shifted(&map, "!", "1", mods(true, false, false, true)),
        Some(Action::Find)
    );
}

/// Linux reports numpad 9 (`NumLock` on) as logical "9" with
/// `PageUp` as the unmodified key. Typing a 9 must not scroll.
#[test]
fn numpad_digits_do_not_trigger_navigation_chords() {
    for mac in [true, false] {
        let map = Keymap::defaults_for(mac);
        for mods in [ModifiersState::empty(), ModifiersState::SHIFT] {
            assert_eq!(
                map.action_for(
                    &Key::Character("9".into()),
                    &Key::Named(NamedKey::PageUp),
                    mods
                ),
                None
            );
        }
    }
}

/// Layouts that remap letters under a modifier (Dvorak – QWERTY ⌘)
/// report a different unmodified letter. Only the typed one counts.
#[test]
fn letters_never_fall_back_to_the_unmodified_key() {
    let map = Keymap::defaults_for(true);
    // Physical K: QWERTY "k" with Cmd, Dvorak "t" without. Cmd+K's
    // action, not Cmd+T's.
    assert_eq!(
        map.action_for(
            &Key::Character("k".into()),
            &Key::Character("t".into()),
            mods(true, false, false, false)
        ),
        Some(Action::ClearPane)
    );
    // Same with Shift held: "I" typed, Dvorak "c" underneath.
    assert_eq!(
        press_shifted(&map, "I", "c", mods(true, false, false, true)),
        None
    );
}

/// Without Shift the unmodified key is never consulted.
#[test]
fn unshifted_symbols_do_not_fall_back() {
    let map = Keymap::defaults_for(true);
    assert_eq!(
        map.action_for(
            &Key::Character("ç".into()),
            &Key::Character("c".into()),
            mods(true, false, true, false)
        ),
        None
    );
}

/// The group chords as a Mac reports them. The digits come with Cmd
/// alone, and go to the groups; with Shift too they are not Flux's
/// (macOS takes 3, 4 and 5 for screenshots). With Shift held, winit
/// gives the symbol as the logical key (`}`, `{`, as
/// `charactersIgnoringModifiers` keeps Shift) and the key itself as
/// `key_without_modifiers` (`]`, `[`); a letter comes as a capital, an
/// arrow as a named key. The same keys without Shift stay the tabs'.
/// The moves up and down are Cmd+Alt with Up and Down; Cmd+Shift with
/// Left and Right, theirs once, is no one's now.
#[test]
fn group_chords_resolve_as_a_mac_reports_them() {
    let mac = Keymap::defaults_for(true);
    let (cmd, cmd_shift) = (
        mods(true, false, false, false),
        mods(true, false, false, true),
    );
    let symbols = ["!", "@", "#", "$", "%", "^", "&", "*", "("];
    for (i, typed) in symbols.iter().enumerate() {
        let key = (i + 1).to_string();
        assert_eq!(press(&mac, &key, cmd), Some(Action::GROUPS[i]), "cmd+{key}");
        let shifted = press_shifted(&mac, typed, &key, cmd_shift);
        assert_eq!(shifted, None, "cmd+shift+{key}");
    }
    let shifted = |typed: &str, base: &str| press_shifted(&mac, typed, base, cmd_shift);
    assert_eq!(shifted("}", "]"), Some(Action::NextGroup));
    assert_eq!(shifted("{", "["), Some(Action::PrevGroup));
    assert_eq!(shifted("T", "t"), Some(Action::NewGroup));
    let cmd_alt = mods(true, false, true, false);
    let moves = [
        (NamedKey::ArrowUp, Action::MoveTabUp),
        (NamedKey::ArrowDown, Action::MoveTabDown),
    ];
    for (key, action) in moves {
        assert_eq!(press_named(&mac, key, cmd_alt), Some(action), "{key:?}");
    }
    for side in [NamedKey::ArrowLeft, NamedKey::ArrowRight] {
        assert_eq!(press_named(&mac, side, cmd_shift), None, "{side:?}");
    }
    assert_eq!(press(&mac, "]", cmd), Some(Action::NextTab));
    assert_eq!(press(&mac, "[", cmd), Some(Action::PrevTab));
}

/// The group chords as Linux reports them: Alt and Ctrl+Alt change no
/// key. The digits come with Alt; with Ctrl+Alt they are not Flux's.
/// The moves up and down are Ctrl+Shift with Page Up and Page Down;
/// Ctrl+Alt with Left and Right, theirs once, is no one's now.
#[test]
fn group_chords_resolve_as_linux_reports_them() {
    let linux = Keymap::defaults_for(false);
    let (alt, ctrl_alt) = (
        mods(false, false, true, false),
        mods(false, true, true, false),
    );
    for (i, group) in Action::GROUPS.into_iter().enumerate() {
        let key = (i + 1).to_string();
        assert_eq!(press(&linux, &key, alt), Some(group), "alt+{key}");
        assert_eq!(press(&linux, &key, ctrl_alt), None, "ctrl+alt+{key}");
    }
    assert_eq!(press(&linux, "]", ctrl_alt), Some(Action::NextGroup));
    assert_eq!(press(&linux, "[", ctrl_alt), Some(Action::PrevGroup));
    assert_eq!(press(&linux, "t", ctrl_alt), Some(Action::NewGroup));
    let ctrl_shift = mods(false, true, false, true);
    let moves = [
        (NamedKey::PageUp, Action::MoveTabUp),
        (NamedKey::PageDown, Action::MoveTabDown),
    ];
    for (key, action) in moves {
        assert_eq!(
            press_named(&linux, key, ctrl_shift),
            Some(action),
            "{key:?}"
        );
    }
    for side in [NamedKey::ArrowLeft, NamedKey::ArrowRight] {
        assert_eq!(press_named(&linux, side, ctrl_alt), None, "{side:?}");
    }
}

/// Each move has one chord on each platform, and that chord runs it
/// and nothing else.
#[test]
fn each_move_is_bound_once_on_each_platform() {
    let platforms = [
        (true, "cmd+alt+up", "cmd+alt+down"),
        (false, "ctrl+shift+pageup", "ctrl+shift+pagedown"),
    ];
    for (mac, up, down) in platforms {
        let map = Keymap::defaults_for(mac);
        for (action, chord) in [(Action::MoveTabUp, up), (Action::MoveTabDown, down)] {
            let bound = map.bindings.iter().filter(|(_, bound)| **bound == action);
            let chords: Vec<String> = bound.map(|(chord, _)| chord.to_config_string()).collect();
            assert_eq!(chords, [chord], "{action:?}, macOS {mac}");
        }
    }
}
