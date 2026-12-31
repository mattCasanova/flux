use std::mem;
use std::time::Instant;

use flux_config::Change;
use flux_mux::Mux;

use super::state::{State, StateStart};
use super::{blink, clock, panes, rail};
use crate::handed::Handed;
use crate::theme_files::ThemeJob;

// The one way to the state. Some things must hold after any change:
// the rail is open or closed as the pointer and the keys now have
// it, and what fills the panes is in step with the mux and the
// layout. No place that changes any of those says so: what changed is
// read from the state as it then is. So the state is kept here, in a
// field no other file can reach, and is handed out to be changed only
// by `change`, which ends by making them hold (`make_it_hold`).
//
// What that holds, and what it does not. Outside this file, a change
// to the tabs or the layout that does not end in the keep cannot be
// written: the compiler refuses it. Inside this file it can: a new
// method here that takes `&mut self` reaches the state with no keep,
// so none is added lightly (see `tick`). And the cell is
// not behind this door: it changes in the engine, which tells the
// renderer a new scale and then hands the router the same
// input, and the keep that follows reads the new cell. That order is
// the engine's to keep. The walk in
// `tests/flux_engine_tests/shells_walk.rs` holds it, and holds that
// the keep does its job after every kind of call.
#[derive(Debug)]
pub(super) struct Door {
    state: State,
}

impl Door {
    pub(super) fn new(start: StateStart, tabs: Mux, handed: Handed<'_>) -> Self {
        let mut door = Self {
            state: State::new(start, tabs),
        };
        let _made = make_it_hold(&mut door.state, handed);
        door
    }

    pub(super) const fn state(&self) -> &State {
        &self.state
    }

    // The change is handed the state for as long as it runs and no
    // longer: a `bool` cannot borrow from it. The change runs, then
    // what must hold after it, both always. True when what is drawn
    // changed, by either.
    pub(super) fn change<F>(&mut self, handed: Handed<'_>, change: F) -> bool
    where
        F: FnOnce(&mut State) -> bool,
    {
        let changed = change(&mut self.state);
        let more_changed = make_it_hold(&mut self.state, handed);
        more_changed || changed
    }

    // The lines of the settings file the settings page asked for, taken
    // once. No keep follows: taking them changes no tab and no room.
    pub(super) fn asked_to_save(&mut self) -> Vec<Change> {
        mem::take(&mut self.state.to_save)
    }

    // As the lines to save are: taken once, and no keep follows.
    pub(super) fn asked_of_the_themes(&mut self) -> Vec<ThemeJob> {
        self.state.colors.take_asked()
    }

    // The clock's way in. It is handed a moment and no measurer, so
    // it could not keep the panes, and it needs none kept: nothing in
    // `clock.rs` changes a tab or the panes' room, which a rail that
    // moves on leaves as it was however far it is open. A thing for
    // the clock to do that can change either does not go there: it is
    // handed a `Handed` and goes through `change`.
    pub(super) fn tick(&mut self, now: Instant) -> bool {
        clock::tick(&mut self.state, now)
    }
}

// What must hold after any change, whatever it was. The rail first,
// as aiming it reads no pane. True when what is drawn changed: the
// rail set off, or the keep changed what a pane shows.
fn make_it_hold(state: &mut State, handed: Handed<'_>) -> bool {
    let set_off = rail::aim(state, handed);
    let shows_another = panes::keep(state, handed);
    blink::keep(state, handed.now);
    set_off || shows_another
}
