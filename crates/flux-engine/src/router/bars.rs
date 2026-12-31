use std::time::Instant;

use super::State;
use crate::constants::BAR_FRAME;

// The bar that slides along the row of a tab whose program is at work
// (`flux-views`, `sidebar/bar.rs`) moves on by the clock alone: a frame is
// owed each so often while one is drawn, and none once the last has gone,
// the sidebar is hidden or the settings have it not move.
#[derive(Debug, Default)]
pub(super) struct Sliding {
    // When the next frame is due. None while no bar slides.
    due: Option<Instant>,
}

fn slides(state: &State) -> bool {
    state.sidebar.shown() && state.sidebar.animates() && state.contents.a_bar_slides()
}

// True when a frame is due, and not between two, however often it is
// asked.
pub(super) fn tick(state: &mut State, now: Instant) -> bool {
    if !slides(state) {
        state.sliding.due = None;
        return false;
    }
    if state.sliding.due.is_some_and(|due| now < due) {
        return false;
    }
    state.sliding.due = Some(now + BAR_FRAME);
    true
}

pub(super) const fn next_frame(state: &State) -> Option<Instant> {
    state.sliding.due
}
