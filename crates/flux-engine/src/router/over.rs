use flux_input::{KeyInput, Wheel};
use flux_keys::Action;
use flux_views::{Hit, MenuHit};

use super::{State, actions, scene};
use crate::handed::Handed;
use crate::over::Did;

pub(super) fn toggle_palette(state: &mut State) {
    state.over.toggle_palette(&state.keymap);
    let _left = state.sidebar.leave_search();
}

pub(super) fn toggle_sheet(state: &mut State) {
    state.over.toggle_sheet();
    let _left = state.sidebar.leave_search();
}

// Before an action runs: what lies over the window is gone, so the action is
// done where it can be seen. But for what opens or closes it, which says so
// itself, and for what edits a line, which is the field's there.
pub(super) fn gives_way_to(state: &mut State, action: Action) {
    match action {
        Action::CommandPalette
        | Action::ShowShortcuts
        | Action::Undo
        | Action::Redo
        | Action::Cut
        | Action::Copy
        | Action::Paste => {}
        Action::NewTab
        | Action::CloseTab
        | Action::NextTab
        | Action::PrevTab
        | Action::SplitRight
        | Action::SplitDown
        | Action::ClosePane
        | Action::FocusPaneLeft
        | Action::FocusPaneRight
        | Action::FocusPaneUp
        | Action::FocusPaneDown
        | Action::ToggleSidebar
        | Action::SidebarRail
        | Action::ToggleFooter
        | Action::OpenSettings
        | Action::Quit => {
            let _was_open = state.over.close();
        }
    }
}

pub(super) fn key(state: &mut State, key: &KeyInput, handed: Handed<'_>) -> bool {
    let did = state.over.key(key, state.modifiers, &state.keymap);
    done(state, did, handed)
}

pub(super) fn typed(state: &mut State, text: &str) -> bool {
    state.over.typed(text, &state.keymap)
}

// A press on a row picks it, one on the rest of it does nothing, and one off
// it closes it and is no press on what is there.
pub(super) fn press(state: &mut State, hit: Option<Hit>, handed: Handed<'_>) -> bool {
    let did = match hit {
        Some(Hit::Menu(MenuHit::Row(row))) => state.over.pick(row),
        Some(Hit::Menu(MenuHit::Ground)) => Did::Nothing,
        Some(
            Hit::Button(_)
            | Hit::Sidebar(_)
            | Hit::Pane(_)
            | Hit::Gap(_)
            | Hit::Foot(_)
            | Hit::Page(_),
        )
        | None => {
            let _was_open = state.over.close();
            Did::Closed
        }
    };
    done(state, did, handed)
}

pub(super) fn turned(state: &mut State, wheel: Wheel) -> bool {
    state.over.scroll(wheel)
}

// At each keep: its list has as many rows in view as there is room for, and
// closes where there is room for none, as it would take the keys unseen. True
// where it closed.
pub(super) fn fit(state: &mut State, handed: Handed<'_>) -> bool {
    if !state.over.has_a_list() {
        return false;
    }
    match scene::over_rows_in_view(state, handed) {
        Some(in_view) => {
            state.over.fit(in_view);
            false
        }
        None => state.over.close(),
    }
}

fn done(state: &mut State, did: Did, handed: Handed<'_>) -> bool {
    match did {
        Did::Nothing => false,
        Did::Changed | Did::Closed => true,
        Did::Picked(action) => {
            actions::run(state, action, handed);
            true
        }
    }
}
