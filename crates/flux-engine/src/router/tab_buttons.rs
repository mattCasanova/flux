use flux_math::Point;
use flux_views::SidebarHit;

use super::{State, actions, tab_menu};
use crate::handed::Handed;

// A press on the sidebar. What a row's own button does is said here, as the
// sidebar keeps no tab: the rest is the sidebar's own.
pub(super) fn press(state: &mut State, hit: SidebarHit, handed: Handed<'_>) -> bool {
    let changed = state.sidebar.press(hit, &mut state.mux);
    match hit {
        SidebarHit::Close(row) => close(state, row) || changed,
        SidebarHit::More(row) => tab_menu::open_under_its_button(state, row, handed) || changed,
        SidebarHit::Row(_) | SidebarHit::Search | SidebarHit::Edge | SidebarHit::Ground => changed,
    }
}

// The old Flux's guard. Closing a tab brings the next row's button under the
// pointer, and the second press of a double click would close a tab nobody
// chose, and whatever runs in it. So a press where the last one closed a tab
// closes none, until the pointer has moved.
fn close(state: &mut State, row: usize) -> bool {
    if state.closed_at.is_some() && state.closed_at == state.pointer {
        return false;
    }
    state.closed_at = state.pointer;
    actions::close_tab_at(state, row);
    true
}

pub(super) fn moved(state: &mut State, to: Option<Point>) {
    if to != state.pointer {
        state.closed_at = None;
    }
}
