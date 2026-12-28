use std::time::Instant;

use flux_mux::PaneId;
use flux_notices::Notice;
use flux_paneframe::{BlockId, BlockPart};

use super::{State, block_keys, editing, way_out};
use crate::constants::{BLOCK_EMPTY, BLOCK_GONE, BLOCK_LOST_ITS_START};
use crate::contents::blocks;
use crate::over::Deed;

// What a row of a thing's menu does, once the menu has closed: the one
// place a deed is done, as `actions::run` is for an action. A thing that
// went while its menu was open has closed its menu already (`over::fit`),
// and the mux does nothing to a tab it no longer holds.
pub(super) fn run(state: &mut State, deed: Deed, now: Instant) {
    log::debug!("deed: {deed:?}");
    match deed {
        Deed::Copy(text) => {
            let _written = editing::write(state, Some(text), now);
        }
        Deed::CopyBlock(pane, block, part) => copy_block(state, pane, (block, part), now),
        Deed::RunAgain(pane, block) => block_keys::run_again_in(state, pane, Some(block), now),
        // The last tab: none is left.
        Deed::CloseTab(tab) => {
            if state.mux.close_tab_by_id(tab) {
                way_out::quit(state);
            }
        }
        Deed::CloseOthers(tab, which) => {
            let _closed = state.mux.close_others(tab, which);
        }
    }
}

// A block's text is read now. What the pick could not copy is said: the
// block went while its menu was open, it has nothing of that part after
// all, or its first lines were dropped and what is copied starts after them.
pub(super) fn copy_block(state: &mut State, pane: PaneId, of: (BlockId, BlockPart), now: Instant) {
    let Some(read) = blocks::text(&state.contents, pane, of) else {
        return say(state, BLOCK_GONE, now);
    };
    if read.text.is_empty() {
        return say(state, BLOCK_EMPTY, now);
    }
    let lost_its_start = read.lost_its_start;
    if editing::write(state, Some(read.text), now) && lost_its_start {
        say(state, BLOCK_LOST_ITS_START, now);
    }
}

pub(super) fn say(state: &mut State, what: &str, now: Instant) {
    state.notices.say(Notice::info(what.to_owned()), now);
}
