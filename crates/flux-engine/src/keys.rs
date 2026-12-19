use flux_views::Action;
use flux_window::{Key, KeyInput, Modifiers, Press};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Binding {
    pub(crate) key: char,
    pub(crate) modifiers: Modifiers,
    pub(crate) action: Action,
}

// A value the state owns, so remapping a key is handing it another
// table: from settings at step 14, from a test today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Keymap {
    bindings: Vec<Binding>,
}

impl Keymap {
    pub(crate) fn new(bindings: &[Binding]) -> Self {
        Self {
            bindings: bindings.to_vec(),
        }
    }

    // Matched on the key without its modifiers ("b" for Cmd+Shift+B),
    // so a binding names the letter and its modifiers apart.
    pub(crate) fn action_for(&self, key: &KeyInput, modifiers: Modifiers) -> Option<Action> {
        if key.press != Press::Pressed || key.repeat {
            return None;
        }
        let Key::Character(pressed) = &key.unmodified else {
            return None;
        };
        self.bindings
            .iter()
            .find(|binding| binding.modifiers == modifiers && is_only(pressed, binding.key))
            .map(|binding| binding.action)
    }
}

fn is_only(text: &str, wanted: char) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|first| first.to_lowercase().eq(wanted.to_lowercase()))
        && chars.next().is_none()
}

#[cfg(test)]
mod tests {
    use flux_views::Action;
    use flux_window::{Key, KeyInput, Modifiers, NamedKey, Press};

    use super::Keymap;
    use crate::constants::{DEFAULT_KEYS, LEADER};

    fn key(text: &str, press: Press, repeat: bool) -> KeyInput {
        KeyInput {
            logical: Key::Character(text.to_owned()),
            unmodified: Key::Character(text.to_owned()),
            text: Some(text.to_owned()),
            press,
            repeat,
        }
    }

    fn press(text: &str) -> KeyInput {
        key(text, Press::Pressed, false)
    }

    fn keymap() -> Keymap {
        Keymap::new(DEFAULT_KEYS)
    }

    #[test]
    fn the_leader_and_b_toggle_the_sidebar() {
        assert_eq!(
            keymap().action_for(&press("b"), LEADER),
            Some(Action::ToggleSidebar)
        );
    }

    #[test]
    fn a_capital_letter_matches_its_binding() {
        assert_eq!(
            keymap().action_for(&press("B"), LEADER),
            Some(Action::ToggleSidebar)
        );
    }

    #[test]
    fn b_alone_is_typing_not_a_binding() {
        assert_eq!(keymap().action_for(&press("b"), Modifiers::default()), None);
    }

    #[test]
    fn an_extra_modifier_is_another_binding() {
        let with_alt = Modifiers {
            alt: true,
            ..LEADER
        };
        assert_eq!(keymap().action_for(&press("b"), with_alt), None);
    }

    #[test]
    fn holding_the_keys_down_toggles_once() {
        let repeat = key("b", Press::Pressed, true);
        assert_eq!(keymap().action_for(&repeat, LEADER), None);
    }

    #[test]
    fn letting_go_does_nothing() {
        let release = key("b", Press::Released, false);
        assert_eq!(keymap().action_for(&release, LEADER), None);
    }

    #[test]
    fn a_named_key_is_not_a_letter() {
        let enter = KeyInput {
            logical: Key::Named(NamedKey::Enter),
            unmodified: Key::Named(NamedKey::Enter),
            text: None,
            press: Press::Pressed,
            repeat: false,
        };
        assert_eq!(keymap().action_for(&enter, LEADER), None);
    }
}
