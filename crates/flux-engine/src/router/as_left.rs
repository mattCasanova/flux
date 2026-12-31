use flux_settings::Change;

use super::{State, live};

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
    for change in changes.into_iter().flatten() {
        state.to_save.extend(change.line());
    }
}
