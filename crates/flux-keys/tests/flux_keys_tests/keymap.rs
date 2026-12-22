use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press};
use flux_keys::{Action, Chord, Keymap, OverrideProblem};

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
fn the_tab_chords_are_the_old_flux_s_on_both_platforms() {
    let mac = [
        (Action::NewTab, "cmd+t"),
        (Action::CloseTab, "cmd+shift+w"),
        (Action::NextTab, "cmd+]"),
        (Action::PrevTab, "cmd+["),
    ];
    let linux = [
        (Action::NewTab, "ctrl+shift+t"),
        (Action::CloseTab, "ctrl+alt+w"),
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

#[test]
fn a_capital_letter_matches_its_binding() {
    assert_eq!(
        Keymap::defaults_for(true).action_for(&press("B"), CMD),
        Some(Action::ToggleSidebar)
    );
}

#[test]
fn a_letter_alone_is_typing_not_a_binding() {
    assert_eq!(
        Keymap::defaults_for(true).action_for(&press("b"), NONE),
        None
    );
}

#[test]
fn an_extra_modifier_is_another_chord() {
    let keymap = Keymap::defaults_for(true);
    assert_eq!(keymap.action_for(&press("b"), CMD_SHIFT), None);
}

#[test]
fn holding_the_keys_down_runs_once() {
    let repeat = KeyInput {
        repeat: true,
        ..press("b")
    };
    assert_eq!(Keymap::defaults_for(true).action_for(&repeat, CMD), None);
}

#[test]
fn letting_go_does_nothing() {
    let release = KeyInput {
        press: Press::Released,
        ..press("b")
    };
    assert_eq!(Keymap::defaults_for(true).action_for(&release, CMD), None);
}

#[test]
fn a_named_key_runs_its_own_binding_not_a_letters() {
    let keymap = keymap(&[(Action::ClosePane, "cmd+enter")]);
    let enter = key(Key::Named(NamedKey::Enter), Key::Named(NamedKey::Enter));
    assert_eq!(keymap.action_for(&enter, CMD), Some(Action::ClosePane));
    assert_eq!(keymap.action_for(&press("e"), CMD), None);
}

#[test]
fn the_typed_symbol_comes_before_the_key_underneath() {
    let keymap = keymap(&[
        (Action::ToggleSidebar, "cmd+shift+!"),
        (Action::ClosePane, "cmd+shift+1"),
    ]);
    assert_eq!(
        keymap.action_for(&typed("!", "1"), CMD_SHIFT),
        Some(Action::ToggleSidebar)
    );
}

#[test]
fn a_letter_never_falls_back_to_another_key_underneath() {
    // Dvorak - QWERTY ⌘: the key typed as I has C underneath.
    let keymap = keymap(&[(Action::ClosePane, "cmd+shift+c")]);
    assert_eq!(keymap.action_for(&typed("I", "c"), CMD_SHIFT), None);
}

#[test]
fn without_shift_nothing_falls_back() {
    let keymap = keymap(&[(Action::ClosePane, "cmd+alt+c")]);
    let cmd_alt = Modifiers { alt: true, ..CMD };
    assert_eq!(keymap.action_for(&typed("ç", "c"), cmd_alt), None);
}

#[test]
fn a_numpad_digit_never_runs_the_named_key_underneath() {
    let keymap = keymap(&[
        (Action::ClosePane, "pageup"),
        (Action::ToggleSidebar, "shift+pageup"),
    ]);
    let nine = key(Key::Character("9".to_owned()), Key::Named(NamedKey::PageUp));
    for modifiers in [NONE, SHIFT] {
        assert_eq!(keymap.action_for(&nine, modifiers), None);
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
        keymap.action_for(&press("b"), CMD),
        Some(Action::ToggleSidebar)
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
        keymap.action_for(&press("s"), alt_control),
        Some(Action::ToggleSidebar)
    );
    assert_eq!(keymap.action_for(&press("b"), CMD), None);
    assert_eq!(
        keymap.chord_for(Action::ToggleSidebar),
        Some(chord("ctrl+alt+s"))
    );
}

#[test]
fn an_empty_chord_unbinds_an_action() {
    let (keymap, problems) = overridden(&[("close_pane", "")]);
    assert_eq!(problems, []);
    assert_eq!(keymap.action_for(&press("w"), CMD), None);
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

#[test]
fn an_action_the_old_flux_had_waits_and_is_no_mistake() {
    let (keymap, problems) = overridden(&[("new_group", "cmd+g"), ("pick_theme", "cmd+k")]);
    assert_eq!(
        said(&problems),
        [
            "[keys] new_group: Flux has no such action yet; kept for when it does",
            "[keys] pick_theme: Flux has no such action yet; kept for when it does",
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
    assert_eq!(keymap.action_for(&press("b"), CMD), Some(Action::ClosePane));
    assert_eq!(keymap.chord_for(Action::ToggleSidebar), None);
    assert_eq!(keymap.action_for(&press("w"), CMD), None);
}
