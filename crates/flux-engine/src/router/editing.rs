use std::time::Instant;

use flux_keys::Action;

use super::keys::Typist;
use super::{State, keys, page, refusal};
use crate::contents::{pages, selected};
use crate::typing::Undoing;

// Cut and copy take what is selected where the keys are: in the search field,
// in a pane's box, in the pane's output, or in the row of the settings page
// being typed in. With nothing selected they do
// nothing. The clipboard is written on the thread that draws, as it is read
// there by a paste, with the same reason and the same cost.
pub(super) fn copy(state: &mut State, now: Instant) {
    let text = match keys::typist(state) {
        Some(Typist::Pane(pane)) => selected::text(&state.contents, pane),
        Some(Typist::Page(pane)) => page::selected_text(state, pane),
        Some(Typist::Sidebar) | None => state.sidebar.selected_text().map(str::to_owned),
        Some(Typist::Over) => None,
    };
    let _written = write(state, text, now);
}

// It is gone from where it was only once the clipboard has it. What a program
// printed is not cut.
pub(super) fn cut(state: &mut State, now: Instant) {
    let typist = keys::typist(state);
    let text = match typist {
        Some(Typist::Pane(pane)) => selected::text_in_the_box(&state.contents, pane),
        Some(Typist::Page(pane)) => page::selected_text(state, pane),
        Some(Typist::Sidebar) | None => state.sidebar.selected_text().map(str::to_owned),
        // Nothing is selected in its field, which has no selection.
        Some(Typist::Over) => None,
    };
    if !write(state, text, now) {
        return;
    }
    match typist {
        Some(Typist::Pane(pane)) => selected::cut_from_the_box(&mut state.contents, pane),
        Some(Typist::Page(pane)) => {
            let _written = pages::cut(&mut state.contents, pane);
        }
        Some(Typist::Sidebar) | None => {
            let _written = state.sidebar.cut();
        }
        Some(Typist::Over) => {}
    }
}

// False where nothing was, which is said on screen but for there being
// nothing to write.
pub(super) fn write(state: &mut State, text: Option<String>, now: Instant) -> bool {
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
    match keys::typist(state) {
        Some(Typist::Pane(pane)) => selected::undo_in_the_box(&mut state.contents, pane, undoing),
        Some(Typist::Page(pane)) => {
            let _changed = match undoing {
                Undoing::Undo => pages::undo(&mut state.contents, pane),
                Undoing::Redo => pages::redo(&mut state.contents, pane),
            };
        }
        Some(Typist::Sidebar) | None => {
            let _changed = match undoing {
                Undoing::Undo => state.sidebar.undo(),
                Undoing::Redo => state.sidebar.redo(),
            };
        }
        // Its field keeps no edits to go back through.
        Some(Typist::Over) => {}
    }
}

// Whether an action has nothing to act on, and its key is then typed: the move
// to another pane where there is one alone, an undo while a program has
// the keys, and a key that scrolls wherever a pane's box has not got them.
// The old Flux's rule.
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
        Action::ScrollLineUp
        | Action::ScrollLineDown
        | Action::ScrollPageUp
        | Action::ScrollPageDown => !keys::pane_with_the_keys(state)
            .is_some_and(|pane| selected::box_has_the_keys(&state.contents, pane)),
        _ => false,
    }
}
