use flux_input::Wheel;
use flux_mux::PaneId;

use super::Contents;
use crate::entry_says::said;
use crate::pane_box::{PaneBox, completes};
use crate::paths::{DetailAsked, DetailFound};

// The menu open over a pane's box, or the list open on the settings page a
// pane holds. There is one at most: it is of the pane that has the keys, and
// closes as that loses them.

pub(crate) fn is_open(contents: &Contents, pane: PaneId) -> bool {
    if let Some(page) = contents.pages.get(&pane) {
        return page.list_is_open();
    }
    let content = contents.panes.get(&pane);
    content.is_some_and(|content| content.menu().is_some())
}

pub(crate) fn show_what_is_hidden(contents: &mut Contents, pane: PaneId) {
    let content = contents.panes.get_mut(&pane);
    if let Some(pane_box) = content.and_then(|content| content.pane_box_mut()) {
        pane_box.show_the_list();
    }
}

pub(crate) fn fit(contents: &mut Contents, pane: PaneId, in_view: Option<usize>) {
    if let Some(page) = contents.pages.get_mut(&pane) {
        return page.fit_the_list(in_view);
    }
    let content = contents.panes.get_mut(&pane);
    if let Some(pane_box) = content.and_then(|content| content.pane_box_mut()) {
        pane_box.fit_the_menu(in_view);
    }
}

// Each is true when what is drawn changed.

pub(crate) fn close(contents: &mut Contents, pane: PaneId) -> bool {
    if let Some(page) = contents.pages.get_mut(&pane) {
        return page.close_the_list();
    }
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.edit_the_box(PaneBox::close_the_menu))
}

pub(crate) fn pick(contents: &mut Contents, pane: PaneId, index: usize) -> bool {
    if let Some(page) = contents.pages.get_mut(&pane) {
        return page.pick_in_the_list(index);
    }
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.pick_in_the_menu(index))
}

pub(crate) fn scroll(contents: &mut Contents, pane: PaneId, wheel: Wheel) -> bool {
    if let Some(page) = contents.pages.get_mut(&pane) {
        return page.scroll_the_list(wheel);
    }
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.edit_the_box(|pane_box| pane_box.scroll_the_menu(wheel)))
}

// The pointer moved onto a row: that row is the one chosen.
pub(crate) fn point_at(contents: &mut Contents, pane: PaneId, index: usize) -> bool {
    if let Some(page) = contents.pages.get_mut(&pane) {
        return page.point_in_the_list(index);
    }
    let content = contents.panes.get_mut(&pane);
    content
        .is_some_and(|content| content.edit_the_box(|pane_box| pane_box.point_at_the_menu(index)))
}

// What is to be asked of the disk for the card beside the menu: the row it
// stands on, once. A page's list has no card.
pub(crate) fn detail_to_ask(contents: &mut Contents, pane: PaneId) -> Option<DetailAsked> {
    let pane_box = contents.panes.get_mut(&pane)?.pane_box_mut()?;
    let path = completes::detail_to_ask(pane_box)?;
    Some(DetailAsked { pane, path })
}

// The pane may have closed since, or its menu, or the menu stands on another
// row. `now` is in seconds since 1970.
pub(crate) fn detail_is(contents: &mut Contents, found: &DetailFound, now: Option<u64>) -> bool {
    let content = contents.panes.get_mut(&found.asked.pane);
    let pane_box = content.and_then(|content| content.pane_box_mut());
    let says = said(&found.entry, now);
    pane_box.is_some_and(|pane_box| completes::detail_is(pane_box, &found.asked.path, says))
}
