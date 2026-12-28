use std::path::Path;

use flux_math::{Rect, Size};
use flux_mux::{Others, Pane, Tab};
use flux_views::Frames as _;

use super::{State, scene};
use crate::constants::{
    TAB_CLOSE, TAB_CLOSE_ABOVE, TAB_CLOSE_BELOW, TAB_CLOSE_OTHERS, TAB_COPY_BRANCH,
    TAB_COPY_FOLDER, TAB_COPY_TITLE,
};
use crate::contents::pages;
use crate::handed::Handed;
use crate::over::{Deed, Offer, Thing};

// The menu of a tab, by its number in the mux: what Matt listed for one tab
// (2026-12-28). The rows that move it among groups wait for groups.
//
// Its row's button lets it down from under itself. True when it opened.
pub(super) fn open_under_its_button(state: &mut State, row: usize, handed: Handed<'_>) -> bool {
    let button = scene::more_button(state, handed, row);
    if button.is_none() {
        log::error!(
            "a tab's menu was asked for at a button that is not drawn: it opens at the pointer"
        );
    }
    button
        .or_else(|| at_the_pointer(state))
        .is_some_and(|from| open(state, row, from))
}

// A right press on its row lets it down from where the pointer is.
pub(super) fn open_at_the_pointer(state: &mut State, row: usize) -> bool {
    at_the_pointer(state).is_some_and(|from| open(state, row, from))
}

fn at_the_pointer(state: &State) -> Option<Rect> {
    let at = state.pointer?;
    Some(Rect {
        origin: at,
        size: Size::new(0.0, 0.0),
    })
}

fn open(state: &mut State, row: usize, from: Rect) -> bool {
    let Some(tab) = state.mux.tabs().get(row) else {
        return false;
    };
    let parts = vec![copies(state, tab), closes(state, tab)];
    state.over.hang(Thing::Tab(tab.id()), parts, from)
}

// A row is offered where it has something to do: no tab is closed above
// the first.
fn closes(state: &State, tab: &Tab) -> Vec<Offer> {
    let id = tab.id();
    let mut offers = vec![offer(TAB_CLOSE, Deed::CloseTab(id))];
    let others = [
        (Others::All, TAB_CLOSE_OTHERS),
        (Others::Above, TAB_CLOSE_ABOVE),
        (Others::Below, TAB_CLOSE_BELOW),
    ];
    let there = others
        .into_iter()
        .filter(|(which, _)| state.mux.others(id, *which) > 0);
    offers.extend(there.map(|(which, name)| offer(name, Deed::CloseOthers(id, which))));
    offers
}

// Of its pane in focus, as its row says them. The title is the one its
// program set, else the tab's own name. No branch is copied of a folder
// that is in no repository, and a folder whose name is not text cannot be
// copied as text. A tab that holds the settings page has nothing to copy.
fn copies(state: &State, tab: &Tab) -> Vec<Offer> {
    if pages::holds(&state.contents, tab.focus()) {
        return Vec::new();
    }
    let says = state.contents.row(tab);
    let branch = says.branch.as_ref().map(|bytes| lossy(bytes.as_bytes()));
    let set = says.title.as_ref().map(|bytes| lossy(bytes.as_bytes()));
    let title = set
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| tab.title(state.home.as_deref()));
    let folder = tab.focused().and_then(Pane::folder).and_then(Path::to_str);
    let rows = [
        branch.map(|branch| Offer {
            name: TAB_COPY_BRANCH,
            says: branch.clone(),
            deed: Deed::Copy(branch),
        }),
        Some(offer(TAB_COPY_TITLE, Deed::Copy(title))),
        folder.map(|folder| offer(TAB_COPY_FOLDER, Deed::Copy(folder.to_owned()))),
    ];
    rows.into_iter().flatten().collect()
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

const fn offer(name: &'static str, deed: Deed) -> Offer {
    Offer {
        name,
        says: String::new(),
        deed,
    }
}
