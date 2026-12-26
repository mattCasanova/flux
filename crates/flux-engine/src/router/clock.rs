use std::time::Instant;

use super::{State, blink, panes, selecting};

// What the clock alone changes: a notice whose time is up comes down, a
// rail that is opening or closing moves on, and the time of a command
// that runs, where its header is in view, reads another, a pane whose
// selection is dragged past its edge scrolls, a cursor that blinks turns
// over, and a program's write to the clipboard that waited is carried out
// (which draws nothing). The two functions
// have a line for each, and one that is in the first and not in the
// second is never woken for. None of them changes a tab or the
// panes' room (`Door::tick` says why that matters).

// True when what is drawn changed.
pub(super) fn tick(state: &mut State, now: Instant) -> bool {
    panes::write_what_programs_copied(state, now);
    let changed = [
        state.notices.expire(now),
        state.sidebar.tick(now),
        state.contents.tick(now),
        selecting::tick(state, now),
        blink::tick(state, now),
    ];
    changed.contains(&true)
}

// The next moment `tick` will have something to do.
pub(super) fn next_wake(state: &State, now: Instant) -> Option<Instant> {
    let wakes = [
        state.notices.deadline(now),
        state.sidebar.next_frame(),
        state.contents.next_tick(),
        state.selects.next_scroll(),
        blink::next_turn(state, now),
    ];
    wakes.into_iter().flatten().min()
}
