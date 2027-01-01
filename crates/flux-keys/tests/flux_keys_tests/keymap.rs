use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press};
use flux_keys::{Action, Chord, KeyIs, Keymap, OverrideProblem};

const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};
const CMD: Modifiers = Modifiers {
    super_key: true,
    ..NONE
};
const CMD_SHIFT: Modifiers = Modifiers { shift: true, ..CMD };
const ALT: Modifiers = Modifiers { alt: true, ..NONE };

fn chord(text: &str) -> Chord {
    Chord::parse(text).unwrap_or_else(|error| panic!("{error}"))
}

fn keymap(bindings: &[(Action, &str)]) -> Keymap {
    let chords: Vec<(Action, Chord)> = bindings
        .iter()
        .map(|&(action, text)| (action, chord(text)))
        .collect();
    Keymap::new(&chords)
}

fn key(logical: Key, unmodified: Key) -> KeyInput {
    KeyInput {
        logical,
        unmodified,
        text: None,
        press: Press::Pressed,
        repeat: false,
    }
}

fn typed(logical: &str, unmodified: &str) -> KeyInput {
    key(
        Key::Character(logical.to_owned()),
        Key::Character(unmodified.to_owned()),
    )
}

fn press(text: &str) -> KeyInput {
    typed(text, text)
}

#[test]
fn every_default_chord_reads_back_from_its_spelling() {
    for mac in [true, false] {
        let keymap = Keymap::defaults_for(mac);
        for &action in Action::ALL {
            let Some(shown) = keymap.chord_for(action) else {
                continue;
            };
            assert_eq!(chord(&shown.to_config_string()), shown);
        }
    }
}

// A default that drifts moves a key under someone's fingers.
#[test]
fn the_tab_and_rail_chords_are_the_old_flux_s_on_both_platforms() {
    let mac = [
        (Action::NewTab, "cmd+t"),
        (Action::CloseTab, "cmd+shift+w"),
        (Action::SidebarRail, "cmd+shift+b"),
        (Action::OpenSettings, "cmd+,"),
        (Action::NextTab, "cmd+]"),
        (Action::PrevTab, "cmd+["),
    ];
    let linux = [
        (Action::NewTab, "ctrl+shift+t"),
        (Action::CloseTab, "ctrl+alt+w"),
        (Action::SidebarRail, "ctrl+alt+b"),
        (Action::OpenSettings, "ctrl+,"),
        (Action::NextTab, "ctrl+pagedown"),
        (Action::PrevTab, "ctrl+pageup"),
    ];
    for (is_mac, chords) in [(true, mac), (false, linux)] {
        let keymap = Keymap::defaults_for(is_mac);
        for (action, spelled) in chords {
            assert_eq!(keymap.chord_for(action), Some(chord(spelled)), "{spelled}");
        }
    }
}

// The old Flux's digits, of its groups: Cmd on a Mac, and Alt on
// Linux, where Ctrl with a digit is the shell's.
#[test]
fn a_digit_goes_to_its_tab_and_the_ninth_to_the_last_on_both_platforms() {
    let actions = [
        Action::Tab1,
        Action::Tab2,
        Action::Tab3,
        Action::Tab4,
        Action::Tab5,
        Action::Tab6,
        Action::Tab7,
        Action::Tab8,
        Action::LastTab,
    ];
    for (is_mac, held, name) in [(true, CMD, "cmd"), (false, ALT, "alt")] {
        let keymap = Keymap::defaults_for(is_mac);
        for (action, digit) in actions.into_iter().zip(1_u8..) {
            let spelled = format!("{name}+{digit}");
            assert_eq!(keymap.chord_for(action), Some(chord(&spelled)));
            assert_eq!(
                keymap.key_is(&press(&digit.to_string()), held),
                KeyIs::Action(action),
                "{spelled}"
            );
        }
        assert_eq!(keymap.key_is(&press("1"), NONE), KeyIs::Typing);
    }
    // No tab has the zero: on a Mac it puts the text's size back.
    assert_eq!(
        Keymap::defaults_for(false).key_is(&press("0"), ALT),
        KeyIs::Typing
    );
}

// The old Flux's keys. A plus is the equals key with Shift where the two
// share a key, and a key of its own elsewhere: each grows the text.
#[test]
fn the_text_size_keys_are_the_old_ones_on_both_platforms() {
    let control = Modifiers {
        control: true,
        ..NONE
    };
    for (is_mac, held, name) in [(true, CMD, "cmd"), (false, control, "ctrl")] {
        let keymap = Keymap::defaults_for(is_mac);
        let with_shift = Modifiers {
            shift: true,
            ..held
        };
        let shown = chord(&format!("{name}+="));
        assert_eq!(keymap.chord_for(Action::FontBigger), Some(shown), "{name}");
        for (typed, with, action) in [
            ("=", held, Action::FontBigger),
            ("+", with_shift, Action::FontBigger),
            ("+", held, Action::FontBigger),
            ("-", held, Action::FontSmaller),
            ("0", held, Action::FontReset),
        ] {
            assert_eq!(
                keymap.key_is(&press(typed), with),
                KeyIs::Action(action),
                "{name} with {typed}"
            );
        }
        assert_eq!(keymap.key_is(&press("="), NONE), KeyIs::Typing);
    }
}

#[test]
fn a_pane_is_maximized_by_the_old_key_on_both_platforms() {
    for (is_mac, spelled) in [(true, "cmd+shift+m"), (false, "ctrl+alt+m")] {
        let keymap = Keymap::defaults_for(is_mac);
        assert_eq!(keymap.chord_for(Action::ZoomPane), Some(chord(spelled)));
    }
}

#[test]
fn a_capital_letter_matches_its_binding() {
    assert_eq!(
        Keymap::defaults_for(true).key_is(&press("B"), CMD),
        KeyIs::Action(Action::ToggleSidebar)
    );
}

#[test]
fn a_letter_alone_is_typing_not_a_binding() {
    assert_eq!(
        Keymap::defaults_for(true).key_is(&press("b"), NONE),
        KeyIs::Typing
    );
}

#[test]
fn an_extra_modifier_is_another_chord() {
    let keymap = Keymap::defaults_for(true);
    assert_eq!(
        keymap.key_is(&press("b"), CMD_SHIFT),
        KeyIs::Action(Action::SidebarRail)
    );
    assert_eq!(keymap.key_is(&press("t"), CMD_SHIFT), KeyIs::Typing);
}

// Held down, the chord runs once: what the system sends again for
// it, and its key let go, is the rest of the chord and no typing.
#[test]
fn a_chord_runs_at_its_press_alone_and_held_down_or_let_go_it_is_the_rest_of_the_chord() {
    let keymap = Keymap::defaults_for(true);
    let held = KeyInput {
        repeat: true,
        ..press("b")
    };
    let let_go = KeyInput {
        press: Press::Released,
        ..press("b")
    };
    assert_eq!(
        keymap.key_is(&press("b"), CMD),
        KeyIs::Action(Action::ToggleSidebar)
    );
    assert_eq!(keymap.key_is(&held, CMD), KeyIs::RestOfChord);
    assert_eq!(keymap.key_is(&let_go, CMD), KeyIs::RestOfChord);
}

#[test]
fn a_key_that_is_no_chords_is_typing_at_its_press_held_down_and_let_go() {
    let keymap = Keymap::defaults_for(true);
    for (key, modifiers) in [(press("b"), NONE), (press("y"), CMD)] {
        let held = KeyInput {
            repeat: true,
            ..key.clone()
        };
        let let_go = KeyInput {
            press: Press::Released,
            ..key.clone()
        };
        for at_any_time in [key, held, let_go] {
            assert_eq!(
                keymap.key_is(&at_any_time, modifiers),
                KeyIs::Typing,
                "{at_any_time:?}"
            );
        }
    }
}

// The answer goes by the modifiers held at this moment and no
// other: with Cmd let go and the key still down, what the system
// sends again is typing.
#[test]
fn a_chords_key_held_on_after_its_modifiers_are_let_go_repeats_as_typing() {
    let held = KeyInput {
        repeat: true,
        ..press("b")
    };
    assert_eq!(
        Keymap::defaults_for(true).key_is(&held, NONE),
        KeyIs::Typing
    );
}

#[test]
fn a_named_key_runs_its_own_binding_not_a_letters() {
    let keymap = keymap(&[(Action::ClosePane, "cmd+enter")]);
    let enter = key(Key::Named(NamedKey::Enter), Key::Named(NamedKey::Enter));
    assert_eq!(keymap.key_is(&enter, CMD), KeyIs::Action(Action::ClosePane));
    assert_eq!(keymap.key_is(&press("e"), CMD), KeyIs::Typing);
}

#[test]
fn the_typed_symbol_comes_before_the_key_underneath() {
    let keymap = keymap(&[
        (Action::ToggleSidebar, "cmd+shift+!"),
        (Action::ClosePane, "cmd+shift+1"),
    ]);
    assert_eq!(
        keymap.key_is(&typed("!", "1"), CMD_SHIFT),
        KeyIs::Action(Action::ToggleSidebar)
    );
}

#[test]
fn a_letter_never_falls_back_to_another_key_underneath() {
    // Dvorak - QWERTY ⌘: the key typed as I has C underneath.
    let keymap = keymap(&[(Action::ClosePane, "cmd+shift+c")]);
    assert_eq!(keymap.key_is(&typed("I", "c"), CMD_SHIFT), KeyIs::Typing);
}

#[test]
fn without_shift_nothing_falls_back() {
    let keymap = keymap(&[(Action::ClosePane, "cmd+alt+c")]);
    let cmd_alt = Modifiers { alt: true, ..CMD };
    assert_eq!(keymap.key_is(&typed("ç", "c"), cmd_alt), KeyIs::Typing);
}

#[test]
fn a_numpad_digit_never_runs_the_named_key_underneath() {
    let keymap = keymap(&[
        (Action::ClosePane, "pageup"),
        (Action::ToggleSidebar, "shift+pageup"),
    ]);
    let nine = key(Key::Character("9".to_owned()), Key::Named(NamedKey::PageUp));
    for modifiers in [NONE, SHIFT] {
        assert_eq!(keymap.key_is(&nine, modifiers), KeyIs::Typing);
    }
}

#[test]
fn two_actions_on_one_chord_leave_it_to_the_first_and_the_log_says_so() {
    let (keymap, lines) = flux_testlog::logged(|| {
        keymap(&[
            (Action::ToggleSidebar, "cmd+b"),
            (Action::ClosePane, "cmd+b"),
        ])
    });
    assert_eq!(
        flux_testlog::at(&lines, log::Level::Error),
        ["toggle_sidebar and close_pane are both bound to cmd+b: toggle_sidebar keeps it"]
    );
    assert_eq!(
        keymap.key_is(&press("b"), CMD),
        KeyIs::Action(Action::ToggleSidebar)
    );
    assert_eq!(keymap.chord_for(Action::ClosePane), None);
}

fn overridden(lines: &[(&str, &str)]) -> (Keymap, Vec<OverrideProblem>) {
    let lines: Vec<(String, String)> = lines
        .iter()
        .map(|&(name, text)| (name.to_owned(), text.to_owned()))
        .collect();
    Keymap::defaults_for(true).with_overrides(&lines)
}

fn said(problems: &[OverrideProblem]) -> Vec<String> {
    problems.iter().map(ToString::to_string).collect()
}

#[test]
fn an_override_rebinds_an_action_and_its_old_chord_does_nothing() {
    let (keymap, problems) = overridden(&[("toggle_sidebar", "ctrl+alt+s")]);
    assert_eq!(problems, []);
    let alt_control = Modifiers {
        control: true,
        alt: true,
        ..NONE
    };
    assert_eq!(
        keymap.key_is(&press("s"), alt_control),
        KeyIs::Action(Action::ToggleSidebar)
    );
    assert_eq!(keymap.key_is(&press("b"), CMD), KeyIs::Typing);
    assert_eq!(
        keymap.chord_for(Action::ToggleSidebar),
        Some(chord("ctrl+alt+s"))
    );
}

#[test]
fn an_empty_chord_unbinds_an_action() {
    let (keymap, problems) = overridden(&[("close_pane", "")]);
    assert_eq!(problems, []);
    assert_eq!(keymap.key_is(&press("w"), CMD), KeyIs::Typing);
    assert_eq!(keymap.chord_for(Action::ClosePane), None);
}

#[test]
fn a_line_that_cannot_be_used_is_named_and_the_rest_still_applies() {
    let (keymap, problems) = overridden(&[
        ("not_an_action", "cmd+q"),
        ("close_pane", "cmd+"),
        ("toggle_sidebar", "cmd+e"),
    ]);
    assert_eq!(
        said(&problems),
        [
            "[keys] close_pane: chord \"cmd+\" has an empty part; keeping its default",
            "[keys] unknown action \"not_an_action\"; ignoring",
        ]
    );
    assert!(problems.iter().all(OverrideProblem::is_mistake));
    assert_eq!(keymap.chord_for(Action::ClosePane), Some(chord("cmd+w")));
    assert_eq!(
        keymap.chord_for(Action::ToggleSidebar),
        Some(chord("cmd+e"))
    );
}

// As a letter held is typed again. Let go, it is the rest of its chord as
// any other is.
#[test]
fn a_key_that_scrolls_runs_again_each_time_the_system_sends_it_held_down() {
    let keymap = Keymap::defaults_for(true);
    let page_up = key(Key::Named(NamedKey::PageUp), Key::Named(NamedKey::PageUp));
    let arrow = key(
        Key::Named(NamedKey::ArrowDown),
        Key::Named(NamedKey::ArrowDown),
    );
    let alt = Modifiers { alt: true, ..NONE };
    for (pressed, with, action) in [
        (page_up, NONE, Action::ScrollPageUp),
        (arrow, alt, Action::ScrollLineDown),
    ] {
        let held = KeyInput {
            repeat: true,
            ..pressed.clone()
        };
        let let_go = KeyInput {
            press: Press::Released,
            ..pressed.clone()
        };
        assert_eq!(keymap.key_is(&pressed, with), KeyIs::Action(action));
        assert_eq!(keymap.key_is(&held, with), KeyIs::Action(action));
        assert_eq!(keymap.key_is(&let_go, with), KeyIs::RestOfChord);
    }
}

// With no leader, so on a Mac and on Linux alike.
#[test]
fn the_keys_that_scroll_are_the_old_flux_s_and_can_be_set_in_the_settings_file() {
    for is_mac in [true, false] {
        let keymap = Keymap::defaults_for(is_mac);
        for (action, spelled) in [
            (Action::ScrollLineUp, "alt+up"),
            (Action::ScrollLineDown, "alt+down"),
            (Action::ScrollPageUp, "pageup"),
            (Action::ScrollPageDown, "pagedown"),
        ] {
            assert_eq!(keymap.chord_for(action), Some(chord(spelled)), "{spelled}");
        }
    }
    let (keymap, problems) = overridden(&[("scroll_page_up", "shift+pageup")]);
    assert_eq!(said(&problems), [""; 0]);
    assert_eq!(
        keymap.chord_for(Action::ScrollPageUp),
        Some(chord("shift+pageup"))
    );
}

#[test]
fn the_keys_that_work_on_a_block_are_the_old_flux_s() {
    let on_a_mac = [
        (Action::PrevBlock, "cmd+shift+up"),
        (Action::NextBlock, "cmd+shift+down"),
        (Action::CopyBlockOutput, "cmd+shift+c"),
        (Action::RerunBlock, "cmd+r"),
        (Action::ClearPane, "cmd+k"),
    ];
    let on_linux = [
        (Action::PrevBlock, "ctrl+alt+up"),
        (Action::NextBlock, "ctrl+alt+down"),
        (Action::CopyBlockOutput, "ctrl+alt+c"),
        (Action::RerunBlock, "ctrl+shift+r"),
        (Action::ClearPane, "ctrl+shift+k"),
    ];
    for (is_mac, chords) in [(true, on_a_mac), (false, on_linux)] {
        let keymap = Keymap::defaults_for(is_mac);
        for (action, spelled) in chords {
            assert_eq!(keymap.chord_for(action), Some(chord(spelled)), "{spelled}");
        }
    }
    let (keymap, problems) = overridden(&[("rerun_block", "cmd+shift+r")]);
    assert_eq!(said(&problems), [""; 0]);
    assert_eq!(
        keymap.chord_for(Action::RerunBlock),
        Some(chord("cmd+shift+r"))
    );
}

#[test]
fn an_action_the_old_flux_had_waits_and_is_no_mistake() {
    let (keymap, problems) = overridden(&[("new_group", "cmd+g"), ("open_config", "cmd+k")]);
    assert_eq!(
        said(&problems),
        [
            "[keys] new_group: Flux has no such action yet; kept for when it does",
            "[keys] open_config: Flux has no such action yet; kept for when it does",
        ]
    );
    assert!(!problems.iter().any(OverrideProblem::is_mistake));
    assert_eq!(keymap, Keymap::defaults_for(true));
}

#[test]
fn a_chord_claimed_twice_goes_to_the_later_name_on_every_run() {
    for run in 0_u8..16 {
        let (keymap, problems) = overridden(&[
            ("toggle_sidebar", "ctrl+alt+k"),
            ("close_pane", "ctrl+alt+k"),
        ]);
        assert_eq!(
            said(&problems),
            ["[keys] toggle_sidebar = \"ctrl+alt+k\" takes over the chord from close_pane"],
            "run {run}"
        );
        assert_eq!(
            keymap.chord_for(Action::ToggleSidebar),
            Some(chord("ctrl+alt+k"))
        );
        assert_eq!(keymap.chord_for(Action::ClosePane), None, "run {run}");
    }
}

#[test]
fn an_action_that_loses_its_default_chord_shows_none() {
    let (keymap, problems) = overridden(&[("close_pane", "cmd+b")]);
    assert_eq!(
        said(&problems),
        ["[keys] close_pane = \"cmd+b\" takes over the chord from toggle_sidebar"]
    );
    assert_eq!(
        keymap.key_is(&press("b"), CMD),
        KeyIs::Action(Action::ClosePane)
    );
    assert_eq!(keymap.chord_for(Action::ToggleSidebar), None);
    assert_eq!(keymap.key_is(&press("w"), CMD), KeyIs::Typing);
}
