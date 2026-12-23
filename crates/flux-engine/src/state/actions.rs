use std::time::Instant;

use flux_keys::Action;
use flux_mux::{Axis, Step, Toward};
use flux_views::MainArea;

use super::{State, scene};

pub(super) fn run(state: &mut State, action: Action, now: Instant) {
    log::debug!("action: {action:?}");
    match action {
        Action::ToggleSidebar => state.sidebar.toggle(),
        Action::Quit => state.quit(),
        Action::NewTab => new_tab(state, now),
        Action::NextTab => cycle_tab(state, Step::Next),
        Action::PrevTab => cycle_tab(state, Step::Previous),
        Action::CloseTab => close_tab(state),
        Action::SplitRight => split(state, Axis::Across, now),
        Action::SplitDown => split(state, Axis::Down, now),
        Action::ClosePane => close_pane(state),
        Action::FocusPaneLeft => focus_toward(state, Toward::Left),
        Action::FocusPaneRight => focus_toward(state, Toward::Right),
        Action::FocusPaneUp => focus_toward(state, Toward::Up),
        Action::FocusPaneDown => focus_toward(state, Toward::Down),
    }
}

fn new_tab(state: &mut State, now: Instant) {
    if let Err(full) = state.mux.new_tab() {
        state.refuse("no new tab", &full, now);
    }
}

const fn cycle_tab(state: &mut State, step: Step) {
    state.mux.cycle_tab(step);
}

// The last tab: none is left.
fn close_tab(state: &mut State) {
    if state.mux.close_tab(state.mux.current()) {
        state.quit();
    }
}

fn split(state: &mut State, axis: Axis, now: Instant) {
    if let Err(refused) = MainArea::split(axis, scene::panes_room(state), &mut state.mux) {
        state.refuse("no split", &refused, now);
    }
}

// The last pane of the last tab: none is left.
fn close_pane(state: &mut State) {
    if state.mux.close_pane() {
        state.quit();
    }
}

fn focus_toward(state: &mut State, toward: Toward) {
    state.mux.focus_toward(toward, scene::panes_room(state));
}
