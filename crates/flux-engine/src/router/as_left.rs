use std::mem;

use flux_config::{Change as Line, WriteError};
use flux_settings::Change;

use super::{State, live};
use crate::news::NotSaved;

// What is kept of the lines a key asked the settings file for.
#[derive(Debug, Default)]
pub(super) struct AsLeft {
    // The lines a key asked for last, each key of the file once. One the
    // settings page has asked for since is the page's.
    asked: Vec<Line>,
    // That one was not saved has been said, and the file has not been
    // read since.
    said: bool,
}

// The key or the button of the sidebar, of its rail or of the footer.
// The window has what it changed at once, and the lines of the settings
// file that say so wait for the engine, as a line the settings page asks
// for does: Flux opens as it was left (Matt, 2026-12-31). It changes once
// a press, so the file is written at the press and a Flux that is killed
// has lost nothing.
pub(super) fn change<F>(state: &mut State, toggle: F)
where
    F: FnOnce(&mut State),
{
    let had = live::has(state);
    toggle(state);
    let has = live::has(state);
    let changes = [
        (had.sidebar.shown != has.sidebar.shown).then_some(Change::SidebarShown(has.sidebar.shown)),
        (had.sidebar.rail != has.sidebar.rail).then_some(Change::SidebarRail(has.sidebar.rail)),
        (had.footer.show != has.footer.show).then_some(Change::FooterShown(has.footer.show)),
    ];
    for line in changes
        .into_iter()
        .flatten()
        .filter_map(|change| change.line())
    {
        the_page_asked(state, &line);
        state.as_left.asked.push(line.clone());
        state.to_save.push(line);
    }
}

// The settings page asked for a line: what becomes of it is the page's
// to say, each time.
pub(super) fn the_page_asked(state: &mut State, line: &Line) {
    let asked = &mut state.as_left.asked;
    asked.retain(|earlier| !(earlier.table == line.table && earlier.key == line.key));
}

// True where lines that were not saved are not said on screen. A person
// who pressed a key asked to see or hide a thing, and it is done: that
// the file does not hold it is said once and not at every press, until
// the file is read again. With no settings file it is not said at all,
// for Flux makes none of its own accord and a person who has none is
// missing nothing. The log has each one.
pub(super) fn keeps_quiet(state: &mut State, not_saved: &NotSaved) -> bool {
    let asked = &state.as_left.asked;
    if !not_saved.changes.iter().all(|line| asked.contains(line)) {
        return false;
    }
    matches!(not_saved.cause, WriteError::NoFile) || mem::replace(&mut state.as_left.said, true)
}

pub(super) const fn the_file_was_read(state: &mut State) {
    state.as_left.said = false;
}
