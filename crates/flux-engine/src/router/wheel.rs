use flux_input::Wheel;
use flux_views::{Hit, OutputSpot};

use super::{State, keys, over, page, pointer, scene};
use crate::contents::menus;
use crate::handed::Handed;
use crate::scrolling::Scrolling;

// A turn of the wheel goes to what is under the pointer, by what
// the views say is there: a pane takes it, whichever pane has the
// focus, and the focus stays where it is; so do a menu and the settings
// page. Nothing else scrolls yet, and while a part holds the pointer nothing is under it. A
// new thing to be under the pointer is a new arm here.
//
// How far a turn goes, and whether it is a scroll at all, is
// `Scrolling`'s to say, and what becomes of it in a pane is what
// fills the pane's. A turn that scrolls nothing is handed to
// nobody.
pub(super) fn turned(state: &mut State, wheel: Wheel, handed: Handed<'_>) -> bool {
    let is_turned = to_what_is_under_it(state, wheel, handed);
    // A menu's rows went by under the pointer: the one under it now is the
    // one chosen, so the row marked is still the one a press takes.
    let _chose = is_turned && pointer::choose_the_row_under_it(state, handed);
    is_turned
}

fn to_what_is_under_it(state: &mut State, wheel: Wheel, handed: Handed<'_>) -> bool {
    // Its list turns wherever over the window the pointer is.
    if state.over.is_open() {
        return over::turned(state, wheel);
    }
    match pointer::under_the_pointer(state, handed) {
        Some(Hit::Pane(pane)) => {
            let spot = pointer::free_pointer(state)
                .and_then(|at| scene::output_spot(state, handed, (pane, at)));
            let over = spot.map(OutputSpot::on);
            Scrolling::of(wheel, state.contents.cell(handed.text), state.keyboard)
                .map(|scrolling| Scrolling { over, ..scrolling })
                .is_some_and(|scrolling| state.contents.scroll(pane, scrolling))
        }
        // It is the menu's even where that has no more to scroll to.
        Some(Hit::Menu(_)) => keys::has_the_menu(state)
            .is_some_and(|pane| menus::scroll(&mut state.contents, pane, wheel)),
        // Its rows, wherever on it the pointer is.
        Some(Hit::Page(_)) => page::turn(state, wheel),
        Some(Hit::Button(_) | Hit::Sidebar(_) | Hit::Gap(_) | Hit::Foot(_)) | None => false,
    }
}
