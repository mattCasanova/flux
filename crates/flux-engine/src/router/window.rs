use super::{State, pointer};

// The window gained the keyboard, or lost it. Each says whether
// what is drawn has changed: a pane's cursor is drawn as the one
// typed at only while the window has the keyboard, so it is drawn
// again when that changes, and not when the window says the same
// twice.
pub(super) const fn gained_keyboard(state: &mut State) -> bool {
    let news = !state.window_has_keyboard;
    state.window_has_keyboard = true;
    news
}

// Losing it also lets go of what the pointer held: the button's
// release may go to another window.
pub(super) const fn lost_keyboard(state: &mut State) -> bool {
    let let_go = pointer::let_go(state);
    let news = state.window_has_keyboard;
    state.window_has_keyboard = false;
    news || let_go
}
