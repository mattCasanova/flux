use std::time::Instant;

use flux_input::Wheel;
use flux_mux::{Layout, PaneId, Tab, TabId};
use flux_notices::Notice;
use flux_views::PageHit;

use super::{State, keys, live, refusal, scene};
use crate::constants::SETTINGS_NOT_SPLIT;
use crate::contents::pages;
use crate::handed::Handed;
use crate::page::{Asked, Page};

// The settings page's side of the router: a switch, as the files beside
// it are. What a key or a press on the page means is the page's to say
// (`page.rs`), and what a setting's row holds the model's
// (`flux-settings`).

// The page comes to the front, in a tab of its own: the one it has, or a
// new one where it is not open. The page is put in the new tab's pane
// here, before the keep that follows, which then starts no shell in it.
pub(super) fn open(state: &mut State, now: Instant) {
    let from = state.mux.current_tab().map(Tab::id);
    if let Some(index) = tab_of_the_page(state) {
        if index != state.mux.current() && state.mux.select_tab(index) {
            pages::came_from(&mut state.contents, from);
        }
        return;
    }
    if let Err(full) = state.mux.new_tab() {
        return refusal::refuse(state, "no settings tab", &full, now);
    }
    let Some(pane) = state.mux.current_tab().map(Tab::focus) else {
        log::error!(
            "a tab was opened for the settings page and none is in front: no page is shown"
        );
        return;
    };
    let shown = Page::new(live::shown(state), state.settings_file.clone(), from);
    pages::open(&mut state.contents, pane, shown);
}

fn tab_of_the_page(state: &State) -> Option<usize> {
    let pane = pages::pane(&state.contents)?;
    let tabs = state.mux.tabs().iter();
    tabs.into_iter()
        .position(|tab| tab.pane_ids().contains(&pane))
}

// The tabs to open with another time. The page's tab is not one: it
// held no shell, and the settings are a key away. None where no other
// tab is left, and where the settings say none are kept.
pub(super) fn tabs_but_its_own(state: &State) -> Option<Layout> {
    if !state.session.restore {
        return None;
    }
    let all = state.mux.layout()?;
    match tab_of_the_page(state) {
        Some(its_own) => all.without_tab(its_own),
        None => Some(all),
    }
}

// A settings tab is one page and no more. True where it is the tab in
// front, and the split asked for is refused in words.
pub(super) fn refuses_a_split(state: &mut State, now: Instant) -> bool {
    let in_front = keys::page_in_front(state).is_some();
    if in_front {
        log::info!("no split: the settings page is in front");
        refusal::show(state, &SETTINGS_NOT_SPLIT, now);
    }
    in_front
}

// What the pages asked for is done, first in every keep: a setting put on
// the window moves the panes, and a page left brings another tab in front.
// True when anything was.
pub(super) fn answer(state: &mut State, now: Instant) -> bool {
    let has_the_keys = keys::page_with_the_keys(state);
    let asked = pages::asked(&mut state.contents, has_the_keys);
    let any = !asked.is_empty();
    for one in asked {
        match one {
            Asked::Set(change) => live::set(state, &change),
            Asked::Refused(why) => say_once(state, why, now),
            Asked::Leave(tab) => leave(state, tab),
        }
    }
    any
}

// Last in every keep: each page is told what the window then has, whatever
// changed it. True when a row says another value.
pub(super) fn show(state: &mut State, handed: Handed<'_>) -> bool {
    if pages::pane(&state.contents).is_none() {
        return false;
    }
    let has = live::shown(state);
    let rows_that_fit = scene::page_rows_that_fit(state, handed);
    pages::show(&mut state.contents, &has, rows_that_fit)
}

pub(super) fn press(state: &mut State, hit: PageHit) -> bool {
    keys::page_in_front(state).is_some_and(|pane| pages::press(&mut state.contents, pane, hit))
}

pub(super) fn turn(state: &mut State, wheel: Wheel) -> bool {
    keys::page_in_front(state).is_some_and(|pane| pages::turn(&mut state.contents, pane, wheel))
}

pub(super) fn selected_text(state: &State, pane: PaneId) -> Option<String> {
    pages::selected_text(&state.contents, pane).map(str::to_owned)
}

// The old Flux's: a button pressed again and again says why it does
// nothing once, and not again while the notice is up.
fn say_once(state: &mut State, why: String, now: Instant) {
    let said = state.notices.current(now);
    if said.is_none_or(|notice| notice.text != why) {
        state.notices.say(Notice::info(why), now);
    }
}

// To the tab that was in front before the page, where it is still open.
fn leave(state: &mut State, tab: Option<TabId>) {
    let tabs = state.mux.tabs().iter();
    let index = tab.and_then(|tab| tabs.into_iter().position(|open| open.id() == tab));
    if let Some(index) = index {
        state.mux.select_tab(index);
    }
}
