use std::collections::HashMap;
use std::collections::hash_map::Entry;

use flux_input::{Key, KeyInput, Modifiers, Press};

use crate::chord::Chord;
use crate::constants::{Action, HELD_RUNS_AGAIN, LATER_ACTIONS, default_chords};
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

// What a key is to the keymap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyIs {
    // The press of a chord: its action runs, once. And each time the
    // system sends it again, held down, where the action is one that
    // runs again so (`HELD_RUNS_AGAIN`).
    Action(Action),
    // A chord held down, as the system sends it again, or let go.
    // It is nobody's: typed, a held Ctrl+Shift+Enter would send a
    // shell Enter after Enter.
    RestOfChord,
    // No chord: whoever has the keys is typed to.
    Typing,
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

    // One answer for a key, so nobody asks whether it runs an action
    // and must then remember to ask whether it is a chord's all the
    // same. It is worked out from the modifiers held now: a chord's
    // key still held after its modifiers are let go repeats as
    // typing.
    #[must_use]
    pub fn key_is(&self, key: &KeyInput, modifiers: Modifiers) -> KeyIs {
        match self.bound(key, modifiers) {
            Some(action) if key.press == Press::Pressed && !key.repeat => KeyIs::Action(action),
            Some(action) if key.press == Press::Pressed && HELD_RUNS_AGAIN.contains(&action) => {
                KeyIs::Action(action)
            }
            Some(_) => KeyIs::RestOfChord,
            None => KeyIs::Typing,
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
    fn bound(&self, key: &KeyInput, modifiers: Modifiers) -> Option<Action> {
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

    use super::{KeyIs, Keymap};
    use crate::chord::Chord;
    use crate::constants::{
        Action, LATER_ACTIONS, LINUX_LEADER, LINUX_SIBLING, MAC_LEADER, MAC_SIBLING,
    };

    const NONE: Modifiers = Modifiers {
        shift: false,
        control: false,
        alt: false,
        super_key: false,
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
                Keymap::defaults_for(mac).key_is(&press("b"), leader),
                KeyIs::Action(Action::ToggleSidebar)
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
            assert_eq!(
                keymap.key_is(&enter, leader),
                KeyIs::Action(Action::SplitRight)
            );
            assert_eq!(
                keymap.key_is(&enter, sibling),
                KeyIs::Action(Action::SplitDown)
            );
            assert_eq!(keymap.key_is(&enter, Modifiers::default()), KeyIs::Typing);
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
                assert_eq!(keymap.key_is(&pressed, leader), KeyIs::Action(action));
                assert_eq!(
                    keymap.key_is(&pressed, Modifiers::default()),
                    KeyIs::Typing,
                    "an arrow alone is the field's or the shell's"
                );
            }
        }
    }

    #[test]
    fn the_leader_and_w_close_the_pane_on_both_platforms() {
        for (mac, leader) in [(true, MAC_LEADER), (false, LINUX_LEADER)] {
            assert_eq!(
                Keymap::defaults_for(mac).key_is(&press("w"), leader),
                KeyIs::Action(Action::ClosePane)
            );
        }
    }

    // The old Flux's: Cmd+V on a Mac, and on Linux Ctrl+Shift+V,
    // as Ctrl+V alone is the shell's ("the next key as it is").
    #[test]
    fn the_leader_and_v_paste_on_both_platforms() {
        for (mac, leader) in [(true, MAC_LEADER), (false, LINUX_LEADER)] {
            assert_eq!(
                Keymap::defaults_for(mac).key_is(&press("v"), leader),
                KeyIs::Action(Action::Paste)
            );
        }
        let ctrl = Modifiers {
            control: true,
            ..NONE
        };
        for mac in [true, false] {
            assert_eq!(
                Keymap::defaults_for(mac).key_is(&press("v"), ctrl),
                KeyIs::Typing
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
    fn the_linux_leader_is_ctrl_and_shift_so_ctrl_alone_reaches_the_shell() {
        let linux = Keymap::defaults_for(false);
        let ctrl = Modifiers {
            control: true,
            ..NONE
        };
        assert_eq!(linux.key_is(&press("b"), ctrl), KeyIs::Typing);
        assert_eq!(
            linux.key_is(&typed("B", "b"), LINUX_LEADER),
            KeyIs::Action(Action::ToggleSidebar)
        );
    }

    #[test]
    fn with_shift_a_symbol_falls_back_to_the_key_underneath() {
        let keymap = keymap(&[(Action::ClosePane, "ctrl+shift+1")]);
        assert_eq!(
            keymap.key_is(&typed("!", "1"), LINUX_LEADER),
            KeyIs::Action(Action::ClosePane)
        );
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
