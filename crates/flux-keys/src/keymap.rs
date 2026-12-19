use std::collections::HashMap;
use std::collections::hash_map::Entry;

use flux_input::{Key, KeyInput, Modifiers, Press};

use crate::chord::Chord;
use crate::constants::{Action, LINUX_LEADER, MAC_LEADER, default_chords};

// A value the state owns, so remapping a key is handing it another
// one: from the settings file's `[keys]` later, from a test today.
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
        let leader = if mac { MAC_LEADER } else { LINUX_LEADER };
        Self::new(&default_chords(leader))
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
    use crate::constants::{Action, LINUX_LEADER, MAC_LEADER};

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
    fn two_actions_on_one_chord_leave_it_to_the_first() {
        let keymap = keymap(&[
            (Action::ToggleSidebar, "cmd+b"),
            (Action::ClosePane, "cmd+b"),
        ]);
        assert_eq!(
            keymap.action_for(&press("b"), CMD),
            Some(Action::ToggleSidebar)
        );
        assert_eq!(keymap.chord_for(Action::ClosePane), None);
    }
}
