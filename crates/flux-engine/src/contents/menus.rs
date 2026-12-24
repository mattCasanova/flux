use flux_input::Wheel;
use flux_mux::PaneId;

use super::Contents;

// The menu open over a pane's box. There is one at most: it is of the pane that
// has the keyboard, and closes as that loses it.

pub(crate) fn is_open(contents: &Contents, pane: PaneId) -> bool {
    let content = contents.panes.get(&pane);
    content.is_some_and(|content| content.menu().is_some())
}

// It has so many of its rows in view. With no room for one it closes, as it
// would take keys unseen.
pub(crate) fn fit(contents: &mut Contents, pane: PaneId, in_view: Option<usize>) {
    let content = contents.panes.get_mut(&pane);
    let Some(pane_box) = content.and_then(|content| content.pane_box_mut()) else {
        return;
    };
    let Some(in_view) = in_view else {
        pane_box.close_the_menu();
        return;
    };
    if let Some((menu, count)) = pane_box.menu_mut() {
        menu.fit(in_view, count);
    }
}

// Each is true when what is drawn changed.

pub(crate) fn close(contents: &mut Contents, pane: PaneId) -> bool {
    let was_open = is_open(contents, pane);
    fit(contents, pane, None);
    was_open
}

pub(crate) fn pick(contents: &mut Contents, pane: PaneId, index: usize) -> bool {
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.pick_in_the_menu(index))
}

pub(crate) fn scroll(contents: &mut Contents, pane: PaneId, wheel: Wheel) -> bool {
    let content = contents.panes.get_mut(&pane);
    let menu = content
        .and_then(|content| content.pane_box_mut())
        .and_then(|pane_box| pane_box.menu_mut());
    menu.is_some_and(|(menu, count)| menu.scroll(wheel, count))
}
