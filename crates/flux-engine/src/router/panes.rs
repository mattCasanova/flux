use std::time::Instant;

use super::{State, refusal, scene};
use crate::contents::{Kept, Unfilled};
use crate::handed::Handed;

// What fills the panes is brought back in step with the mux and the
// layout, and where a pane's shell could not be started the mux is
// brought back in step with that. The panes are kept, each pane that
// could not be filled is acted on, and they are kept once more, as a
// closed pane changes the room of the rest: twice at most, whatever
// comes of it, as this runs on the thread that draws and each try
// starts a process. True when what a pane shows changed.
//
// This file is no switch: it holds a rule, the one rule kept beside
// the router. The rule is the state's and no part's: it joins
// the mux, what fills the panes and the notices, and no one of them
// knows the other two.
pub(super) fn keep(state: &mut State, handed: Handed<'_>) -> bool {
    let first = keep_once(state, handed);
    if first.unfilled.is_empty() {
        return first.changed;
    }
    for pane in &first.unfilled {
        without_a_shell(state, pane, handed.now);
    }
    for still in keep_once(state, handed).unfilled {
        log::error!(
            "{:?} has no shell and was not closed for it: it is drawn empty",
            still.pane
        );
    }
    true
}

fn keep_once(state: &mut State, handed: Handed<'_>) -> Kept {
    let room = scene::panes_room(state);
    state
        .contents
        .keep(&state.mux, room, handed.text, handed.pixels)
}

// A pane no shell could be started for is not kept: it is closed, a
// notice says why, and the person is where they were before whatever
// opened it, as when a split or a tab is refused. Closed the mux's
// way alone, a split's pane would hand the focus to the pane after
// it and a new tab's would leave the last tab in front. The only
// pane there is stays, with the reason in it where its shell would
// be: closed, it would take Flux with it, and Flux never closes
// without saying why.
fn without_a_shell(state: &mut State, unfilled: &Unfilled, now: Instant) {
    let pane = unfilled.pane;
    let why = flux_log::chain(&unfilled.why);
    if state.mux.holds_one_pane() {
        log::warn!("{pane:?} stays open to say why it has no shell: {why}");
        state.contents.say_in(unfilled);
        return;
    }
    // It is not the only pane, so a tab is left.
    let _none_left = state.mux.close_pane_by_id(pane);
    if let Some((tab, focus)) = state.contents.was() {
        state.mux.put_back(tab, focus);
    }
    refusal::refuse(state, &format!("{pane:?} is closed"), &why, now);
}
