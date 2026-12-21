use std::collections::HashMap;
use std::collections::hash_map::Entry;

use flux_input::{Key, KeyInput, Modifiers, Press};

use crate::chord::Chord;
use crate::constants::{Action, LATER_ACTIONS, default_chords};
use crate::error::OverrideProblem;

// A value the state owns, so remapping a key is handing it another
// one: from the settings file's `[keys]`, or from a test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymap {
    bindings: HashMap<Chord, Action>,
    // The chord the menu and the command palette show for an action:
    // the first one bound to it.
    shown: HashMap<Action, Chord>,
}

impl Keymap {
    #[must_use]
    pub fn defaults() -> Self {
        Self::defaults_for(cfg!(target_os = "macos"))
    }

    // Apart from `defaults`, so a test checks both platforms' on either.
    #[must_use]
    pub fn defaults_for(mac: bool) -> Self {
        Self::new(&default_chords(mac))
    }

    // Two actions on one chord is a mistake in the table: the first
    // keeps the chord, and the error says which lost it.
    #[must_use]
    pub fn new(bindings: &[(Action, Chord)]) -> Self {
        let mut keymap = Self {
            bindings: HashMap::new(),
            shown: HashMap::new(),
        };
        for &(action, chord) in bindings {
            match keymap.bindings.entry(chord) {
                Entry::Occupied(taken) => log::error!(
                    "{} and {} are both bound to {}: {} keeps it",
                    taken.get().name(),
                    action.name(),
                    chord.to_config_string(),
                    taken.get().name()
                ),
                Entry::Vacant(free) => {
                    free.insert(action);
                    keymap.shown.entry(action).or_insert(chord);
                }
            }
        }
        keymap
    }

    // `[keys]`: each line rebinds one action, and an empty chord
    // unbinds it. Lines go in the order of their action names, so when
    // two claim one chord the later name takes it on every run.
    #[must_use]
    pub fn with_overrides(
        mut self,
        overrides: &[(String, String)],
    ) -> (Self, Vec<OverrideProblem>) {
        let mut by_name: Vec<&(String, String)> = overrides.iter().collect();
        by_name.sort_unstable();
        let mut problems = Vec::new();
        for (name, text) in by_name {
            let Some(action) = Action::from_name(name) else {
                problems.push(if LATER_ACTIONS.contains(&name.as_str()) {
                    OverrideProblem::NotYet(name.clone())
                } else {
                    OverrideProblem::UnknownAction(name.clone())
                });
                continue;
            };
            let chord = if text.trim().is_empty() {
                None
            } else {
                match Chord::parse(text) {
                    Ok(chord) => Some(chord),
                    Err(why) => {
                        problems.push(OverrideProblem::BadChord {
                            action: name.clone(),
                            why,
                        });
                        continue;
                    }
                }
            };
            self.bindings.retain(|_, bound| *bound != action);
            self.shown.remove(&action);
            let Some(chord) = chord else {
                continue;
            };
            self.shown.insert(action, chord);
            if let Some(previous) = self.bindings.insert(chord, action) {
                problems.push(OverrideProblem::TakesOver {
                    action: name.clone(),
                    chord: text.clone(),
                    from: previous.name(),
                });
                self.show_another(previous, chord);
            }
        }
        (self, problems)
    }

    // An action that lost the chord it showed shows another it still
    // has, or none.
    fn show_another(&mut self, action: Action, lost: Chord) {
        if self.shown.get(&action) != Some(&lost) {
            return;
        }
        self.shown.remove(&action);
        let left = self
            .bindings
            .iter()
            .filter(|&(_, bound)| *bound == action)
            .map(|(&chord, _)| chord)
            .min_by_key(|chord| chord.to_config_string());
        if let Some(chord) = left {
            self.shown.insert(action, chord);
        }
    }

    // The key as typed is tried first. A chord names the key without
    // Shift (ctrl+shift+1), but with Shift held the typed key is its
    // symbol (`!`), so when Shift made a symbol the key underneath gets
    // a second try. Only then: letters never need it, and skipping them
    // keeps layouts that move letters under a modifier ("Dvorak -
    // QWERTY ⌘") from firing the chord of another key. Both must be
    // characters: on Linux, numpad 9 has PageUp underneath, and typing
    // a 9 must not scroll.
    #[must_use]
    pub fn action_for(&self, key: &KeyInput, modifiers: Modifiers) -> Option<Action> {
        if key.press != Press::Pressed || key.repeat {
            return None;
        }
        let lookup = |pressed: &Key| {
            Chord::from_key(pressed, modifiers).and_then(|chord| self.bindings.get(&chord).copied())
        };
        lookup(&key.logical).or_else(|| {
            let shifted_symbol = modifiers.shift
                && matches!(&key.logical, Key::Character(typed) if !typed.chars().any(char::is_alphabetic))
                && matches!(key.unmodified, Key::Character(_));
            shifted_symbol.then(|| lookup(&key.unmodified)).flatten()
        })
    }

    #[must_use]
    pub fn chord_for(&self, action: Action) -> Option<Chord> {
        self.shown.get(&action).copied()
    }
}

#[cfg(test)]
mod tests {
    use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press};

    use super::Keymap;
    use crate::chord::Chord;
    use crate::constants::{
        Action, LATER_ACTIONS, LINUX_LEADER, LINUX_SIBLING, MAC_LEADER, MAC_SIBLING,
    };
    use crate::error::OverrideProblem;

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
    const CMD: Modifiers = MAC_LEADER;
    const CMD_SHIFT: Modifiers = Modifiers {
        shift: true,
        ..MAC_LEADER
    };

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
    fn the_leader_and_b_toggle_the_sidebar_on_both_platforms() {
        for (mac, leader) in [(true, MAC_LEADER), (false, LINUX_LEADER)] {
            assert_eq!(
                Keymap::defaults_for(mac).action_for(&press("b"), leader),
                Some(Action::ToggleSidebar)
            );
        }
    }

    // The old Flux's: Cmd+Enter and Cmd+Shift+Enter on a Mac.
    #[test]
    fn enter_with_the_leader_splits_right_and_with_its_sibling_splits_down() {
        let enter = key(Key::Named(NamedKey::Enter), Key::Named(NamedKey::Enter));
        for (mac, leader, sibling) in [
            (true, MAC_LEADER, MAC_SIBLING),
            (false, LINUX_LEADER, LINUX_SIBLING),
        ] {
            let keymap = Keymap::defaults_for(mac);
            assert_eq!(keymap.action_for(&enter, leader), Some(Action::SplitRight));
            assert_eq!(keymap.action_for(&enter, sibling), Some(Action::SplitDown));
            assert_eq!(keymap.action_for(&enter, Modifiers::default()), None);
        }
    }

    // The old Flux's: Cmd and an arrow on a Mac.
    #[test]
    fn an_arrow_with_the_leader_moves_the_focus_that_way_on_both_platforms() {
        let arrows = [
            (NamedKey::ArrowLeft, Action::FocusPaneLeft),
            (NamedKey::ArrowRight, Action::FocusPaneRight),
            (NamedKey::ArrowUp, Action::FocusPaneUp),
            (NamedKey::ArrowDown, Action::FocusPaneDown),
        ];
        for (mac, leader) in [(true, MAC_LEADER), (false, LINUX_LEADER)] {
            let keymap = Keymap::defaults_for(mac);
            for (arrow, action) in arrows {
                let pressed = key(Key::Named(arrow), Key::Named(arrow));
                assert_eq!(keymap.action_for(&pressed, leader), Some(action));
                assert_eq!(
                    keymap.action_for(&pressed, Modifiers::default()),
                    None,
                    "an arrow alone is the field's or the shell's"
                );
            }
        }
    }

    #[test]
    fn the_leader_and_w_close_the_pane_on_both_platforms() {
        for (mac, leader) in [(true, MAC_LEADER), (false, LINUX_LEADER)] {
            assert_eq!(
                Keymap::defaults_for(mac).action_for(&press("w"), leader),
                Some(Action::ClosePane)
            );
        }
    }

    #[test]
    fn every_action_runs_from_the_chord_shown_for_it_on_both_platforms() {
        for mac in [true, false] {
            let keymap = Keymap::defaults_for(mac);
            for &action in Action::ALL {
                let shown = keymap.chord_for(action);
                let bound = shown.and_then(|chord| keymap.bindings.get(&chord).copied());
                assert_eq!(bound, Some(action), "{action:?}, mac: {mac}");
            }
        }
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
    fn the_linux_leader_is_ctrl_and_shift_so_ctrl_alone_reaches_the_shell() {
        let linux = Keymap::defaults_for(false);
        let ctrl = Modifiers {
            control: true,
            ..NONE
        };
        assert_eq!(linux.action_for(&press("b"), ctrl), None);
        assert_eq!(
            linux.action_for(&typed("B", "b"), LINUX_LEADER),
            Some(Action::ToggleSidebar)
        );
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
    fn with_shift_a_symbol_falls_back_to_the_key_underneath() {
        let keymap = keymap(&[(Action::ClosePane, "ctrl+shift+1")]);
        assert_eq!(
            keymap.action_for(&typed("!", "1"), LINUX_LEADER),
            Some(Action::ClosePane)
        );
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

    #[test]
    fn no_action_waits_that_flux_already_has() {
        for name in LATER_ACTIONS {
            assert_eq!(Action::from_name(name), None, "{name}");
        }
        for (index, name) in LATER_ACTIONS.iter().enumerate() {
            assert!(!LATER_ACTIONS[index + 1..].contains(name), "{name} twice");
        }
    }
}
