use super::{State, pointer};
use crate::handed::Handed;

// The window gained the keyboard, or lost it. Each says whether
// what is drawn has changed: a pane's cursor is drawn as the one
// typed at only while the window has the keyboard, so it is drawn
// again when that changes, and not when the window says the same
// twice. Gained, the person may come from another terminal: what they ran
// there is looked for, so that the first Up has it, and so is the branch of
// each prompt, which they may have changed there.
pub(super) fn gained_keyboard(state: &mut State) -> bool {
    let news = !state.window_has_keyboard;
    state.window_has_keyboard = true;
    if news {
        state.history.read_again();
        state.contents.branches_may_be_others();
    }
    news
}

// Losing it also lets go of what the pointer held: the button's
// release may go to another window. And a thing's menu closes, as the
// old Flux's did: it was asked for by a press, and the next is elsewhere.
// The palette and the sheet stay.
pub(super) fn lost_keyboard(state: &mut State, handed: Handed<'_>) -> bool {
    let let_go = pointer::let_go(state, handed);
    let closed = state.over.close_what_is_hung();
    let news = state.window_has_keyboard;
    state.window_has_keyboard = false;
    news || let_go || closed
}
