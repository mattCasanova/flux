use flux_input::{Composed, Composing, KeyInput};
use flux_keys::Action;

use super::{State, actions};
use crate::handed::Handed;

// A chord's action comes first, whatever has the keys: only a key
// the keymap gives no action is typing.
pub(super) fn key(state: &mut State, key: &KeyInput, handed: Handed<'_>) -> bool {
    match state.keymap.action_for(key, state.modifiers) {
        Some(action) => {
            state.menu.key_may_run(action, handed.now) && {
                actions::run(state, action, handed);
                true
            }
        }
        None => typing(state, key),
    }
}

// The menu's side of one press: the system may send a chord that is
// also a menu line's key here, to `key`, or to both.
pub(super) fn pick(state: &mut State, action: Action, handed: Handed<'_>) -> bool {
    state.menu.menu_may_run(action, handed.now) && {
        actions::run(state, action, handed);
        true
    }
}

// The search field is the one place typing goes today, and it takes
// no key without the focus. A second place must be chosen here by
// who has the keys, never tried in turn: what a place gives back is
// whether what is shown changed, not whether it took the key.
fn typing(state: &mut State, key: &KeyInput) -> bool {
    state.sidebar.key(key, state.modifiers)
}

// What an input method sends is typing, and goes where `typing`
// does: it is never a chord, so the keymap is not asked.
pub(super) fn composing(state: &mut State, composing: &Composing) -> bool {
    state.sidebar.compose(composing)
}

pub(super) fn composed(state: &mut State, composed: &Composed) -> bool {
    state.sidebar.composed(&composed.text)
}
