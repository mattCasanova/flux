use flux_input::Wheel;
use flux_mux::PaneId;

use super::Contents;
use crate::pane_box::PaneBox;

// The menu open over a pane's box. There is one at most: it is of the pane that
// has the keyboard, and closes as that loses it.

pub(crate) fn is_open(contents: &Contents, pane: PaneId) -> bool {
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
    let content = contents.panes.get_mut(&pane);
    if let Some(pane_box) = content.and_then(|content| content.pane_box_mut()) {
        pane_box.fit_the_menu(in_view);
    }
}

// Each is true when what is drawn changed.

pub(crate) fn close(contents: &mut Contents, pane: PaneId) -> bool {
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.edit_the_box(PaneBox::close_the_menu))
}

pub(crate) fn pick(contents: &mut Contents, pane: PaneId, index: usize) -> bool {
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.pick_in_the_menu(index))
}

pub(crate) fn scroll(contents: &mut Contents, pane: PaneId, wheel: Wheel) -> bool {
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.edit_the_box(|pane_box| pane_box.scroll_the_menu(wheel)))
}
