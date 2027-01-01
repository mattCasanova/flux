use std::time::Instant;

use flux_keys::Action;
use flux_mux::{Axis, Step, Toward};
use flux_paneframe::Beside;
use flux_views::MainArea;

use super::{
    State, as_left, block_keys, editing, foot, live, over, page, paste, refusal, scene,
    scroll_keys, way_out,
};
use crate::constants::TEXT_SIZE_STEP;
use crate::handed::Handed;
use crate::typing::Undoing;

// No arm makes or drops a shell: the door the state was handed
// through brings what fills the panes back in step with the mux
// after it.
pub(super) fn run(state: &mut State, action: Action, handed: Handed<'_>) {
    log::debug!("action: {action:?}");
    over::gives_way_to(state, action);
    match action {
        Action::CommandPalette => over::toggle_palette(state),
        Action::ShowShortcuts => over::toggle_sheet(state),
        Action::PickTheme => over::toggle_themes(state),
        Action::ToggleSidebar => as_left::change(state, |state| state.sidebar.toggle()),
        Action::SidebarRail => as_left::change(state, |state| state.sidebar.toggle_rail()),
        Action::ToggleFooter => as_left::change(state, foot::toggle),
        Action::Quit => way_out::quit(state),
        Action::NewTab => new_tab(state, handed.now),
        Action::NextTab => cycle_tab(state, Step::Next),
        Action::PrevTab => cycle_tab(state, Step::Previous),
        Action::Tab1
        | Action::Tab2
        | Action::Tab3
        | Action::Tab4
        | Action::Tab5
        | Action::Tab6
        | Action::Tab7
        | Action::Tab8 => numbered_tab(state, action),
        Action::LastTab => last_tab(state),
        Action::CloseTab => close_tab(state),
        Action::SplitRight => split(state, Axis::Across, handed),
        Action::SplitDown => split(state, Axis::Down, handed),
        Action::ClosePane => close_pane(state),
        Action::FocusPaneLeft => focus_toward(state, Toward::Left, handed),
        Action::FocusPaneRight => focus_toward(state, Toward::Right, handed),
        Action::FocusPaneUp => focus_toward(state, Toward::Up, handed),
        Action::FocusPaneDown => focus_toward(state, Toward::Down, handed),
        Action::Undo => editing::undo(state, Undoing::Undo),
        Action::Redo => editing::undo(state, Undoing::Redo),
        Action::Cut => editing::cut(state, handed.now),
        Action::Copy => editing::copy(state, handed.now),
        Action::Paste => paste::paste(state, handed.now),
        Action::OpenSettings => page::open(state, handed.now),
        Action::ScrollLineUp => scroll_keys::by_lines(state, 1.0),
        Action::ScrollLineDown => scroll_keys::by_lines(state, -1.0),
        Action::ScrollPageUp => scroll_keys::by_pages(state, 1.0),
        Action::ScrollPageDown => scroll_keys::by_pages(state, -1.0),
        Action::PrevBlock => block_keys::step(state, Beside::Above),
        Action::NextBlock => block_keys::step(state, Beside::Below),
        Action::CopyBlockOutput => block_keys::copy_output(state, handed.now),
        Action::RerunBlock => block_keys::run_again(state, handed.now),
        Action::ClearPane => block_keys::clear(state, handed.now),
        Action::FontBigger => live::step_text_size(state, TEXT_SIZE_STEP),
        Action::FontSmaller => live::step_text_size(state, -TEXT_SIZE_STEP),
        Action::FontReset => live::reset_text_size(state),
        Action::ZoomPane => zoom_pane(state),
    }
}

fn new_tab(state: &mut State, now: Instant) {
    if let Err(full) = state.mux.new_tab() {
        refusal::refuse(state, "no new tab", &full, now);
    }
}

const fn cycle_tab(state: &mut State, step: Step) {
    state.mux.cycle_tab(step);
}

// A digit past the last tab does nothing, as a browser's.
fn numbered_tab(state: &mut State, action: Action) {
    let Some(index) = action.numbered_tab() else {
        log::error!("{action:?} is run as a numbered tab and has no number: no tab is picked");
        return;
    };
    state.mux.select_tab(index);
}

const fn last_tab(state: &mut State) {
    state.mux.select_last_tab();
}

fn close_tab(state: &mut State) {
    close_tab_at(state, state.mux.current());
}

// The last tab: none is left.
pub(super) fn close_tab_at(state: &mut State, index: usize) {
    if state.mux.close_tab(index) {
        way_out::quit(state);
    }
}

fn split(state: &mut State, axis: Axis, handed: Handed<'_>) {
    if page::refuses_a_split(state, handed.now) {
        return;
    }
    let room = scene::panes_room(state, handed);
    let cell = state.contents.cell(handed.text);
    if let Err(refused) = MainArea::split(axis, room, cell, &mut state.mux) {
        refusal::refuse(state, "no split", &refused, handed.now);
    }
}

// A gap held is let go: it is not there while one pane has the room, and
// the same key pressed again would put it back under a hold that no move
// had ended.
fn zoom_pane(state: &mut State) {
    if state.mux.toggle_zoom() {
        state.main_area.let_go();
    }
}

// The last pane of the last tab: none is left.
fn close_pane(state: &mut State) {
    if state.mux.close_pane() {
        way_out::quit(state);
    }
}

fn focus_toward(state: &mut State, toward: Toward, handed: Handed<'_>) {
    state
        .mux
        .focus_toward(toward, scene::panes_room(state, handed));
}
