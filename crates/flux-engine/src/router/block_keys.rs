use std::time::Instant;

use flux_mux::{PaneId, Tab};
use flux_paneframe::{Beside, BlockId, BlockPart, NoClear, Picking};

use super::{State, deeds, keys};
use crate::constants::{
    BLOCK_COMMAND_RUNS, BLOCK_GONE, BLOCK_LINE_NOT_KEPT, BLOCK_LINE_TOO_LONG, BLOCK_NO_BOX,
    BLOCK_NONE_TO_COPY, BLOCK_NONE_TO_RUN, CLEAR_FULL_SCREEN, CLEAR_NO_PROMPT, CLEAR_NO_SHELL,
};
use crate::contents::blocks;
use crate::pane_shell::picks::NoRerun;

// The keys that work on a block, the old Flux's: they act on the pane in
// focus. A key comes here only from a prompt (`editing::declines`), and a
// line of the menu bar from anywhere.

// None where it holds the settings page, which has no blocks.
fn pane(state: &State) -> Option<PaneId> {
    let pane = state.mux.current_tab().map(Tab::focus)?;
    keys::page_in_front(state).is_none().then_some(pane)
}

// The pick goes to the block above or below, and the view with it.
pub(super) fn step(state: &mut State, way: Beside) {
    let Some(pane) = pane(state) else {
        return;
    };
    let _drawn = blocks::pick(&mut state.contents, pane, Picking::Beside(way));
}

// A press that selected nothing picks the block it was on, and lets the
// pick go where it was on none. True when what is drawn changed.
pub(super) fn press(state: &mut State, pane: PaneId, on: Option<BlockId>) -> bool {
    let what = on.map_or(Picking::Nothing, Picking::Block);
    blocks::pick(&mut state.contents, pane, what)
}

// All of the block picked out, for a copy with nothing selected.
pub(super) fn picked_text(state: &State, pane: PaneId) -> Option<String> {
    let block = blocks::picked(&state.contents, pane)?;
    let read = blocks::text(&state.contents, pane, (block, BlockPart::Both))?;
    Some(read.text).filter(|text| !text.is_empty())
}

pub(super) fn has_none_to_copy(state: &State) -> bool {
    pane(state).is_none_or(|pane| blocks::to_act_on(&state.contents, pane).is_none())
}

// What the block picked out wrote, or with none picked the newest whose
// command has ended.
pub(super) fn copy_output(state: &mut State, now: Instant) {
    let block =
        pane(state).and_then(|pane| Some((pane, blocks::to_act_on(&state.contents, pane)?)));
    match block {
        Some((pane, block)) => deeds::copy_block(state, pane, (block, BlockPart::Output), now),
        None => deeds::say(state, BLOCK_NONE_TO_COPY, now),
    }
}

pub(super) fn run_again(state: &mut State, now: Instant) {
    match pane(state) {
        Some(pane) => run_again_in(state, pane, None, now),
        None => deeds::say(state, BLOCK_NONE_TO_RUN, now),
    }
}

// The line of that block, or with none named of the one a key acts on, goes
// back in its pane's box, which then has the keys: the pane is in focus.
// Why not is said.
pub(super) fn run_again_in(state: &mut State, pane: PaneId, block: Option<BlockId>, now: Instant) {
    let _was_there = state.sidebar.leave_search();
    let _focused = state.mux.focus_pane(pane);
    let why = match blocks::run_again(&mut state.contents, pane, block) {
        Ok(()) => return,
        Err(NoRerun::NoBlock) => BLOCK_NONE_TO_RUN,
        Err(NoRerun::CommandRuns) => BLOCK_COMMAND_RUNS,
        Err(NoRerun::NoBox) => BLOCK_NO_BOX,
        Err(NoRerun::Gone) => BLOCK_GONE,
        Err(NoRerun::NotKept) => BLOCK_LINE_NOT_KEPT,
        Err(NoRerun::TooLong) => BLOCK_LINE_TOO_LONG,
    };
    deeds::say(state, why, now);
}

// The pane in focus is cleared down to its shell's prompt, which is sent
// nothing: the old Flux's Cmd+K. What is typed in its box stays. Why not
// is said.
pub(super) fn clear(state: &mut State, now: Instant) {
    let cleared = pane(state).map_or(Err(NoClear::NoShell), |pane| {
        blocks::clear(&mut state.contents, pane)
    });
    let why = match cleared {
        Ok(()) => return,
        Err(NoClear::NoShell) => CLEAR_NO_SHELL,
        Err(NoClear::FullScreen) => CLEAR_FULL_SCREEN,
        Err(NoClear::CommandRuns) => BLOCK_COMMAND_RUNS,
        Err(NoClear::NoPrompt) => CLEAR_NO_PROMPT,
    };
    deeds::say(state, why, now);
}
