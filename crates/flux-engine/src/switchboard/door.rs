use std::time::Instant;

use super::panes;
use super::state::{State, StateStart};
use crate::handed::Handed;

// The one way to the state. What fills the panes must be brought
// back in step with the mux and the layout after anything that may
// have changed either, and no place that opens or closes a pane, or
// changes a pane's room, says so: what changed is read from the mux
// and the layout as they then are. So the state is kept here, in a
// field no other file can reach, and is handed out to be changed
// only by `change`, which keeps the panes when the change is done.
//
// What that holds, and what it does not. Outside this file, a change
// to the tabs or the layout that does not end in the keep cannot be
// written: the compiler refuses it. Inside this file it can: a new
// method here that takes `&mut self` reaches the state with no keep,
// so none is added lightly (see `expire_notices`). And the cell is
// not behind this door: it changes in the engine, which tells the
// renderer a new scale and then hands the switchboard the same
// input, and the keep that follows reads the new cell. That order is
// the engine's to keep. The walk in
// `tests/flux_engine_tests/shells_walk.rs` holds it, and holds that
// the keep does its job after every kind of call.
#[derive(Debug)]
pub(super) struct Door {
    state: State,
}

impl Door {
    pub(super) fn new(start: StateStart, handed: Handed<'_>) -> Self {
        let mut door = Self {
            state: State::new(start),
        };
        let _made = panes::keep(&mut door.state, handed);
        door
    }

    pub(super) const fn state(&self) -> &State {
        &self.state
    }

    // The change is handed the state for as long as it runs and no
    // longer: a `bool` cannot borrow from it. The change runs, then
    // the keep, both always. True when what is drawn changed: the
    // change said so, or the keep changed what a pane shows.
    pub(super) fn change<F>(&mut self, handed: Handed<'_>, change: F) -> bool
    where
        F: FnOnce(&mut State) -> bool,
    {
        let changed = change(&mut self.state);
        let shows_another = panes::keep(&mut self.state, handed);
        shows_another || changed
    }

    // The clock's way in. It is handed a moment and no measurer, so
    // it could not keep the panes, and it needs none kept: taking a
    // notice down changes no tab and no layout, and this is all it
    // can do. A second thing for the clock to do that can change a
    // tab or the layout does not go beside this one: it is handed a
    // `Handed` and goes through `change`.
    pub(super) fn expire_notices(&mut self, now: Instant) -> bool {
        self.state.notices.expire(now)
    }
}
