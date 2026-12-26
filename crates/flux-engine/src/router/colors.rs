use std::collections::VecDeque;
use std::time::Instant;

use flux_color::Color;
use flux_config::rows::THEME_NAME;
use flux_notices::Notice;
use flux_theme::Slot;

use super::{State, live, refusal};
use crate::constants::{COLOR_NOT_CHANGED, COPY_NOT_NAMED, NOW_ON_A_COPY};
use crate::news::NotSaved;
use crate::theme_files::{ColorAsked, Colored, ThemeJob};

// A color set on the settings page. It is written in a theme's file on a
// thread of its own, and the window has it when word is back: the theme
// read again from its file, as one color set may change those that follow
// it. The old Flux's rule holds (Matt, 2026-12-26): a theme that ships is
// never changed, a copy of it is, and the copy becomes the theme in use.
#[derive(Debug, Default)]
pub(super) struct Colors {
    // A color was asked of the themes folder and word of it is not back.
    on_its_way: bool,
    // Those asked for since, in order. One is asked at a time: the first
    // color set in a theme that ships makes the copy, and the next must go
    // in that copy and make no second.
    waiting: VecDeque<(Slot, Color)>,
    // What the engine has not yet taken for the thread that writes themes.
    asked: Vec<ThemeJob>,
    // Copies made that the settings file does not name yet.
    copies: Vec<String>,
}

impl Colors {
    pub(super) fn take_asked(&mut self) -> Vec<ThemeJob> {
        std::mem::take(&mut self.asked)
    }
}

pub(super) fn set(state: &mut State, slot: Slot, color: Color) {
    state.colors.waiting.push_back((slot, color));
    ask_the_next(state);
}

fn ask_the_next(state: &mut State) {
    if state.colors.on_its_way {
        return;
    }
    let Some((slot, color)) = state.colors.waiting.pop_front() else {
        return;
    };
    state.colors.on_its_way = true;
    state.colors.asked.push(ThemeJob::Color(ColorAsked {
        theme: state.theme_named.clone(),
        slot,
        color,
    }));
}

// Word of a color is back. Set, the window is on the theme it was set in,
// and a copy is named in the settings file as a theme picked is. Not set,
// a notice says why and the window is as it was.
pub(super) fn hear(state: &mut State, colored: Colored, now: Instant) -> bool {
    state.colors.on_its_way = false;
    match colored.result {
        Ok(set_in) => {
            state.theme = *set_in.theme;
            if set_in.is_a_copy {
                state.to_save.push(THEME_NAME.set_to(&set_in.name));
                state.colors.copies.push(set_in.name.clone());
                let says = format!("{NOW_ON_A_COPY}{}", set_in.title);
                state.notices.say(Notice::info(says), now);
            }
            state.theme_named = Some(set_in.name);
        }
        Err(why) => refusal::show(state, &format!("{COLOR_NOT_CHANGED}{why}"), now),
    }
    ask_the_next(state);
    true
}

// The settings file names a theme: a copy it names is the person's own
// from then on, never to be taken away.
pub(super) fn the_file_names(state: &mut State, named: Option<&str>) {
    state
        .colors
        .copies
        .retain(|copy| Some(copy.as_str()) != named);
}

// A line of the settings file was not written. Where it is the name of a
// copy made for a color, the copy cannot be the theme in use: it is taken
// away, the window goes back to the theme the file names, and the colors
// that waited to go in the copy are dropped. The old Flux's: a copy that
// nothing names would be made again at every start.
pub(super) fn not_saved(state: &mut State, not_saved: &NotSaved, now: Instant) {
    let copies = &state.colors.copies;
    let unnamed = copies
        .iter()
        .position(|copy| not_saved.changes.contains(&THEME_NAME.set_to(copy)));
    let Some(unnamed) = unnamed else {
        return refusal::show(state, &flux_log::chain(not_saved), now);
    };
    let copy = state.colors.copies.swap_remove(unnamed);
    state.colors.waiting.clear();
    state.colors.asked.push(ThemeJob::Discard(copy));
    live::back_to_the_files_theme(state);
    refusal::show(state, &COPY_NOT_NAMED, now);
}
