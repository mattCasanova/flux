use std::time::Instant;

use std::sync::Arc;

use flux_config::rows::FONT_SIZE;
use flux_config::{Config, Sidebar as SidebarSettings};
use flux_notices::Notice;
use flux_settings::{Change, Has};
use flux_theme::{DEFAULT_THEME, Theme};
use flux_views::SidebarForm;

use super::state::sidebar_form;
use super::{State, as_left, colors, refusal};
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
            theme_named,
            problems,
            face,
        } => (live, (theme, theme_named), problems, face),
    };
    let had = has(state);
    let wanted = had.with_what_changed(state.live, says);
    // The engine hands the renderer a font it has not been told, and has
    // the panes kept again in the new cell.
    let face_wanted = state.face.with_what_changed(&state.face_said, &face);
    let recolored = take_the_theme(state, theme);
    let changed = recolored || wanted != had || face_wanted != state.face;
    put(state, had, wanted);
    state.face = face_wanted;
    state.live = says;
    state.face_said = face;
    as_left::the_file_was_read(state);
    let news = news_of(&state.problems, &problems).cloned();
    state.problems = problems;
    match &news {
        Some(problem) => refusal::show(state, problem, now),
        None if changed => state
            .notices
            .say(Notice::info("settings applied".to_owned()), now),
        None => {}
    }
    changed || news.is_some()
}

// The problem to say on screen, of those a read found. One that the read
// before found too is not said again: Flux reads the file after each line
// it writes there, and a press of a key would say it every time. Where
// they are not the same, the first that is new, or the first left
// standing when another has gone.
fn news_of<'a>(said: &[String], found: &'a [String]) -> Option<&'a String> {
    if said == found {
        return None;
    }
    let new = found.iter().find(|problem| !said.contains(problem));
    new.or_else(|| found.first())
}

// The theme is taken as any setting is: where the file names another than
// it did, the window is on that one; and where it names the same, the
// window is on its colors as they now are, unless the window is on another
// that the file has not come to name. True when the window's colors
// changed.
fn take_the_theme(state: &mut State, (theme, named): (Box<Theme>, Option<String>)) -> bool {
    let is_the_files = state.theme_named == state.theme_said;
    let names_another = named != state.theme_said;
    state.theme_said.clone_from(&named);
    colors::the_file_names(state, named.as_deref());
    if !(names_another || is_the_files) {
        return false;
    }
    state.theme_named = named;
    let recolored = *theme != state.theme;
    state.theme = *theme;
    recolored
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
        rules: state.contents.rules(),
        keeps_tabs: state.session.restore,
    }
}

// What the window runs on, as the settings file would say it.
fn settings(state: &State) -> Config {
    let mut settings = has(state).settings(&state.face);
    settings.theme.name.clone_from(&state.theme_named);
    settings
}

// What the settings page shows, and what a press on it works from.
pub(super) fn shown(state: &State) -> Has {
    Has {
        config: settings(state),
        theme: state.theme.clone(),
        themes: Arc::clone(&state.themes),
        fonts: Arc::clone(&state.fonts),
    }
}

// A setting changed on the page. The window has it at once, and its line
// of the file waits for the engine, which hands it to the writer. `live`
// is what the file last said and stays so: the file has not said this yet.
// The sidebar's width is not handed on: it is saved as a width dragged to
// is, when the window settles with it.
pub(super) fn set(state: &mut State, change: &Change) {
    if let Change::Color(slot, color) = change {
        return colors::set(state, *slot, *color);
    }
    let had = has(state);
    let mut settings = settings(state);
    change.put_in(&mut settings);
    put(state, had, Live::of(&settings));
    state.face = FaceNamed::of(&settings);
    if let Change::Theme(name) = change {
        put_on_the_theme(state, name);
    }
    if matches!(change, Change::SidebarWidth(_)) {
        return;
    }
    if let Some(line) = change.line() {
        as_left::the_page_asked(state, &line);
        state.to_save.push(line);
    }
}

// The terminal's text so many points larger, or smaller, for this run
// alone: a key writes no line of the settings file, which stays as the
// person set it (the old Flux's rule). Within what the file may say.
pub(super) fn step_text_size(state: &mut State, points: f32) {
    let range = FONT_SIZE.kind;
    let size = settings(state).font.size + points;
    set_text_size(state, size.clamp(range.least, range.most));
}

// Back to the size the settings file says.
pub(super) fn reset_text_size(state: &mut State) {
    let said = state.live.settings(&state.face_said).font.size;
    set_text_size(state, said);
}

fn set_text_size(state: &mut State, size: f32) {
    let had = has(state);
    let mut settings = settings(state);
    settings.font.size = size;
    put(state, had, Live::of(&settings));
}

// The window is on a theme picked from the list, in the colors the list
// has of it. The file's own colors of it come with the read that follows
// the write.
fn put_on_the_theme(state: &mut State, name: &str) {
    let listed = state.themes.iter().find(|theme| theme.name == name);
    let Some(listed) = listed else {
        log::error!(
            "the theme picked is in no list of {} themes: the window keeps its colors until the settings file is read",
            state.themes.len()
        );
        state.theme_named = Some(name.to_owned());
        return;
    };
    state.theme = listed.theme.clone();
    state.theme_named = Some(name.to_owned());
}

// The window goes back to the theme the settings file names, in the colors
// the list has of it.
pub(super) fn back_to_the_files_theme(state: &mut State) {
    let said = state.theme_said.clone();
    let name = said.as_deref().unwrap_or(DEFAULT_THEME);
    let listed = state.themes.iter();
    let listed = listed
        .into_iter()
        .find(|theme| theme.name.eq_ignore_ascii_case(name));
    match listed {
        Some(listed) => state.theme = listed.theme.clone(),
        None => log::error!(
            "the theme the settings file names is in no list of {} themes: the window keeps its colors until the file is read",
            state.themes.len()
        ),
    }
    state.theme_named = said;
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
        wanted.rules,
    );
    state.footer = wanted.footer;
    state.session.restore = wanted.keeps_tabs;
}
