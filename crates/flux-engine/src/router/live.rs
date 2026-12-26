use std::time::Instant;

use flux_config::{Config, Sidebar as SidebarSettings};
use flux_notices::Notice;
use flux_settings::Change;
use flux_views::SidebarForm;

use super::state::sidebar_form;
use super::{State, refusal};
use crate::contents;
use crate::live::{FaceNamed, Live, SettingsRead};

// The settings file changed while Flux runs. What it says now and did not
// say before is taken, and the rest is left as the window has it
// (`Live::with_what_changed`). A width dragged to is saved in the file and
// read back here, which is no change: the window has it.
pub(super) fn take(state: &mut State, read: SettingsRead, now: Instant) -> bool {
    let (says, theme, problems, face) = match read {
        SettingsRead::Refused(why) => {
            refusal::show(state, &why, now);
            return true;
        }
        SettingsRead::Taken {
            live,
            theme,
            problems,
            face,
        } => (live, theme, problems, face),
    };
    let had = has(state);
    let wanted = had.with_what_changed(state.live, says);
    // The engine hands the renderer a font it has not been told, and has
    // the panes kept again in the new cell.
    let face_wanted = state.face.with_what_changed(&state.face_said, &face);
    let changed = *theme != state.theme || wanted != had || face_wanted != state.face;
    state.theme = *theme;
    put(state, had, wanted);
    state.face = face_wanted;
    state.live = says;
    state.face_said = face;
    match problems.first() {
        Some(problem) => refusal::show(state, problem, now),
        None if changed => state
            .notices
            .say(Notice::info("settings applied".to_owned()), now),
        None => {}
    }
    changed || !problems.is_empty()
}

// What the window has of the settings it takes as it runs, whatever the
// file says: a sidebar is as its key and its edge left it.
pub(super) const fn has(state: &State) -> Live {
    let (shown, rail) = match state.sidebar.form() {
        SidebarForm::Hidden { as_rail } => (false, as_rail),
        SidebarForm::Rail => (true, true),
        SidebarForm::Full => (true, false),
    };
    Live {
        sidebar: SidebarSettings {
            shown,
            rail,
            animate: state.sidebar.animates(),
            width: state.sidebar.width(),
        },
        padding: state.main_area.padding(),
        terminal: state.contents.terminal(),
        scrollback_lines: state.contents.scrollback_lines(),
        footer: state.footer,
    }
}

// What the window runs on, as the settings file would say it: what the
// settings page shows, and what a press on it works from.
pub(super) fn settings(state: &State) -> Config {
    has(state).settings(&state.face)
}

// A setting changed on the page. The window has it at once, and its line
// of the file waits for the engine, which hands it to the writer. `live`
// is what the file last said and stays so: the file has not said this yet.
// The sidebar's width is not handed on: it is saved as a width dragged to
// is, when the window settles with it.
pub(super) fn set(state: &mut State, change: &Change) {
    let had = has(state);
    let mut settings = had.settings(&state.face);
    change.put_in(&mut settings);
    put(state, had, Live::of(&settings));
    state.face = FaceNamed::of(&settings.font);
    if !matches!(change, Change::SidebarWidth(_)) {
        state.to_save.push(change.line());
    }
}

// The one way a setting reaches a running window. The keep that follows
// tells each shell the size its pane has in the new cell.
pub(super) fn put(state: &mut State, had: Live, wanted: Live) {
    let form = |sidebar: SidebarSettings| (sidebar.shown, sidebar.rail);
    if form(had.sidebar) != form(wanted.sidebar) {
        state.sidebar.set_form(sidebar_form(wanted.sidebar));
    }
    state.sidebar.set_width(wanted.sidebar.width);
    state.sidebar.set_animate(wanted.sidebar.animate);
    state.main_area.set_padding(wanted.padding);
    contents::live::take(
        &mut state.contents,
        wanted.terminal,
        wanted.scrollback_lines,
    );
    state.footer = wanted.footer;
}
