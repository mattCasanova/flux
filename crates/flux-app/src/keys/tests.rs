//! Tests of the keymap, with the key presses they share.

use std::collections::HashMap;

use winit::keyboard::{Key, ModifiersState, NamedKey};

use super::chord::NAMED_KEYS;
use super::*;

mod layouts;
mod pressed;
mod registry;

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "one flag for each modifier key, in the order `Chord` holds them"
)]
fn mods(cmd: bool, ctrl: bool, alt: bool, shift: bool) -> ModifiersState {
    let mut m = ModifiersState::empty();
    if cmd {
        m |= ModifiersState::SUPER;
    }
    if ctrl {
        m |= ModifiersState::CONTROL;
    }
    if alt {
        m |= ModifiersState::ALT;
    }
    if shift {
        m |= ModifiersState::SHIFT;
    }
    m
}

/// The Mac's defaults with each `(action, chord)` of `rebound` put
/// over them, as a config's `[keys]` table would.
fn mac_with(rebound: &[(&str, &str)]) -> Keymap {
    let overrides: HashMap<String, String> = rebound
        .iter()
        .map(|(action, chord)| ((*action).to_string(), (*chord).to_string()))
        .collect();
    Keymap::defaults_for(true).with_overrides(&overrides)
}

/// A key press where Shift does not change the character.
fn press(map: &Keymap, key: &str, mods: ModifiersState) -> Option<Action> {
    let key = Key::Character(key.into());
    map.action_for(&key, &key, mods)
}

/// A key press as winit reports it with Shift held: `typed` is the
/// logical key, `base` is `key_without_modifiers()`.
fn press_shifted(map: &Keymap, typed: &str, base: &str, mods: ModifiersState) -> Option<Action> {
    map.action_for(
        &Key::Character(typed.into()),
        &Key::Character(base.into()),
        mods,
    )
}

/// Every action's name and the chord shown for it, in one layout.
fn layout(mac: bool) -> Vec<(String, String)> {
    let map = Keymap::defaults_for(mac);
    Action::ALL
        .iter()
        .map(|a| (a.info().name.to_string(), map.chord_of(*a).expect("bound")))
        .collect()
}

fn agreed(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter()
        .map(|(n, c)| (n.to_string(), c.to_string()))
        .collect()
}

fn press_named(map: &Keymap, key: NamedKey, mods: ModifiersState) -> Option<Action> {
    map.action_for(&Key::Named(key), &Key::Named(key), mods)
}
