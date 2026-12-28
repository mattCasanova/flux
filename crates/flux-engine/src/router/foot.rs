use std::time::Instant;

use flux_mux::Tab;
use flux_notices::Notice;
use flux_views::{FootHit, FootIs, FootLook};

use super::State;
use crate::contents::{completions, frames};
use crate::picking::{Offered, Pick};
use crate::typing::ReadBy;

// The strip is there where the settings ask for it, but while the program
// in the pane in focus has the whole screen (Matt, 2026-12-27): its buttons
// are a prompt's, and vim has none. The panes have its room then.
pub(super) fn is(state: &State) -> FootIs {
    let focus = state.mux.current_tab().map(Tab::focus);
    let is_taken = focus.is_some_and(|pane| frames::has_the_whole_screen(&state.contents, pane));
    match (state.footer.show, is_taken) {
        (false, _) => FootIs::Off,
        (true, true) => FootIs::Away,
        (true, false) if state.footer.muted => FootIs::Shown(FootLook::Muted),
        (true, false) => FootIs::Shown(FootLook::Colorful),
    }
}

// Its key and its button: for this window, as the sidebar's key is, and
// the settings file is not written.
pub(super) const fn toggle(state: &mut State) {
    state.footer.show = !state.footer.show;
}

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
