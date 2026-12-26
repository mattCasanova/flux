use std::time::Instant;

use flux_config::Sidebar as SidebarSettings;
use flux_notices::Notice;

use super::state::sidebar_form;
use super::{State, refusal};
use crate::contents;
use crate::live::{Live, SettingsRead};

// The settings file changed while Flux runs. What it says now and did not
// say before is taken, and the rest is left as the window has it: a sidebar
// closed with its key stays closed while another setting is changed.
pub(super) fn take(state: &mut State, read: SettingsRead, now: Instant) -> bool {
    let (live, theme, problems, face) = match read {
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
    // A width dragged to is saved in the file, and read back here.
    let was = Live {
        sidebar: SidebarSettings {
            width: state.sidebar.width(),
            ..state.live.sidebar
        },
        ..state.live
    };
    // The renderer has the font named already, and the keep that follows
    // tells each shell its size in the new cell.
    let changed = *theme != state.theme || live != was || face.is_some();
    state.theme = *theme;
    sidebar(state, was.sidebar, live.sidebar);
    state.main_area.set_padding(live.padding);
    contents::live::take(&mut state.contents, live.terminal, live.scrollback_lines);
    state.footer = live.footer;
    state.live = live;
    match problems.first() {
        Some(problem) => refusal::show(state, problem, now),
        None if changed => state
            .notices
            .say(Notice::info("settings applied".to_owned()), now),
        None => {}
    }
    changed || !problems.is_empty()
}

fn sidebar(state: &mut State, was: SidebarSettings, says: SidebarSettings) {
    if (was.shown, was.rail) != (says.shown, says.rail) {
        state.sidebar.set_form(sidebar_form(says));
    }
    if (was.width - says.width).abs() > f32::EPSILON {
        state.sidebar.set_width(says.width);
    }
    state.sidebar.set_animate(says.animate);
}
