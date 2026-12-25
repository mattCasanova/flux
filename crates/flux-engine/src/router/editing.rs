use std::time::Instant;

use flux_keys::Action;

use super::{State, keys, refusal};
use crate::contents::selected;
use crate::typing::Undoing;

// Cut and copy take what is selected where the keys are: in the search field,
// in a pane's box, or in the pane's output. With nothing selected they do
// nothing. The clipboard is written on the thread that draws, as it is read
// there by a paste, with the same reason and the same cost.
pub(super) fn copy(state: &mut State, now: Instant) {
    let text = match keys::pane_with_the_keys(state) {
        Some(pane) => selected::text(&state.contents, pane),
        None => state.sidebar.selected_text().map(str::to_owned),
    };
    let _written = write(state, text, now);
}

// It is gone from where it was only once the clipboard has it. What a program
// printed is not cut.
pub(super) fn cut(state: &mut State, now: Instant) {
    let pane = keys::pane_with_the_keys(state);
    let text = match pane {
        Some(pane) => selected::text_in_the_box(&state.contents, pane),
        None => state.sidebar.selected_text().map(str::to_owned),
    };
    if !write(state, text, now) {
        return;
    }
    match pane {
        Some(pane) => selected::cut_from_the_box(&mut state.contents, pane),
        None => {
            let _written = state.sidebar.cut();
        }
    }
}

// False where nothing was, which is said on screen but for there being
// nothing to write.
fn write(state: &mut State, text: Option<String>, now: Instant) -> bool {
    let Some(text) = text else {
        log::debug!("nothing is selected: nothing is copied");
        return false;
    };
    match state.clipboard.write(text) {
        Ok(()) => true,
        Err(unwritten) => {
            refusal::refuse(
                state,
                "nothing is copied",
                &flux_log::chain(&unwritten),
                now,
            );
            false
        }
    }
}

pub(super) fn undo(state: &mut State, undoing: Undoing) {
    match keys::pane_with_the_keys(state) {
        Some(pane) => selected::undo_in_the_box(&mut state.contents, pane, undoing),
        None => {
            let _changed = match undoing {
                Undoing::Undo => state.sidebar.undo(),
                Undoing::Redo => state.sidebar.redo(),
            };
        }
    }
}

// Whether an action has nothing to act on, and its key is then typed: the move
// to another pane where there is one alone, and an undo while a program has
// the keys. The old Flux's rule.
pub(super) fn declines(state: &State, action: Action) -> bool {
    match action {
        Action::FocusPaneLeft
        | Action::FocusPaneRight
        | Action::FocusPaneUp
        | Action::FocusPaneDown => state
            .mux
            .current_tab()
            .is_some_and(|tab| tab.pane_ids().len() == 1),
        Action::Undo | Action::Redo => keys::pane_with_the_keys(state)
            .is_some_and(|pane| !selected::box_has_the_keys(&state.contents, pane)),
        _ => false,
    }
}
