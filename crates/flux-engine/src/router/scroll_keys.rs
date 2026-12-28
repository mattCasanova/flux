use flux_input::Wheel;
use flux_math::RowsUp;
use flux_mux::Tab;
use flux_views::Frames as _;

use super::{State, keys, page};
use crate::constants::PAGE_KEY_NOTCHES;
use crate::scrolling::Scrolling;

// The keys that scroll are a turn of the wheel over the pane in focus: so
// its view goes through the lines kept, a line or as much as it shows at
// a time, or the settings page it holds turns. A key comes here only from
// a prompt (`editing::declines`), the old Flux's rule: a program that has
// the keys has PageUp too. A line of the menu bar comes from anywhere, and
// is to such a program what the wheel is.

pub(super) fn by_lines(state: &mut State, up: f32) {
    if !turns_the_page(state, up) {
        scroll(state, |_| up);
    }
}

pub(super) fn by_pages(state: &mut State, up: f32) {
    if !turns_the_page(state, up * PAGE_KEY_NOTCHES) {
        scroll(state, |shown| up * shown);
    }
}

fn turns_the_page(state: &mut State, notches: f32) -> bool {
    keys::page_in_front(state).is_some() && {
        let _turned = page::turn(state, Wheel::Lines { x: 0.0, y: notches });
        true
    }
}

// So many rows up, said from how many the pane shows.
fn scroll(state: &mut State, rows: impl FnOnce(f32) -> f32) {
    let Some(pane) = state.mux.current_tab().map(Tab::focus) else {
        return;
    };
    let Some(frame) = state.contents.frame(pane) else {
        return;
    };
    let scrolling = Scrolling {
        by: RowsUp::new(rows(frame.room_for_rows().get())),
        keyboard: state.keyboard,
        over: None,
    };
    let _moved = state.contents.scroll(pane, scrolling);
}
