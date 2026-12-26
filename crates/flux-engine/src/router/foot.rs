use std::time::Instant;

use flux_mux::Tab;
use flux_notices::Notice;
use flux_views::FootHit;

use super::State;
use crate::contents::completions;
use crate::picking::{Offered, Pick};
use crate::typing::ReadBy;

// A press on the strip at the window's foot, which says the pane in focus of
// the tab in front: its folder and its branch are buttons, and the rest of
// it is nobody's.
pub(super) fn press(state: &mut State, hit: FootHit, now: Instant) -> bool {
    let pick = match hit {
        FootHit::Folder => Pick::Folder,
        FootHit::Branch => Pick::Branch,
        FootHit::Changes | FootHit::Ground => return false,
    };
    let Some(pane) = state.mux.current_tab().map(Tab::focus) else {
        return false;
    };
    let by = ReadBy {
        home: state.home.as_deref(),
        rules: state.contents.rules(),
    };
    let offered = completions::offer(&mut state.contents, pane, pick, by);
    answered(state, offered, now)
}

// Why a button offers nothing is said on screen and not in the log: nothing
// failed. True when what is drawn changed.
pub(super) fn answered(state: &mut State, offered: Offered<bool>, now: Instant) -> bool {
    let Some(why) = offered.refused else {
        return offered.new;
    };
    state.notices.say(Notice::info(why.to_string()), now);
    true
}
