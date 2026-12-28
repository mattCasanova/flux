use std::time::Instant;

use super::{State, editing, way_out};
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
