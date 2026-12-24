use std::time::Instant;

use super::{State, pointer, scene};

// A rail is open while the pointer is on it. A pointer that a part
// holds is that part's: a gap dragged across a rail does not open it.
// What else holds it open is the sidebar's own to know. True when it
// set off, or turned round.
pub(super) fn aim(state: &mut State, now: Instant) -> bool {
    let pointed_at =
        pointer::free_pointer(state).is_some_and(|at| scene::on_the_sidebar(state, at, now));
    state.sidebar.aim(pointed_at, now)
}
