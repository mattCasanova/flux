use flux_math::RowsUp;
use flux_mux::PaneId;
use flux_paneframe::{By, Selecting, Spot};

use super::Contents;
use crate::pane_box::PaneBox;
use crate::pane_content::PaneContent;
use crate::typing::Undoing;

// What is selected in a pane, of its output or in its box: of one of the two at
// most. Each that changes something is true when what is drawn is another.

pub(crate) fn select(contents: &mut Contents, pane: PaneId, what: Selecting) -> bool {
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.select(what))
}

pub(crate) fn scroll_to(contents: &mut Contents, pane: PaneId, by: RowsUp, to: Spot) -> bool {
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.scroll_the_selection(by, to))
}

pub(crate) fn has_begun(contents: &Contents, pane: PaneId) -> bool {
    let content = contents.panes.get(&pane);
    content.is_some_and(PaneContent::selects)
}

// The box's where anything is selected in that, and else its output's.
pub(crate) fn text(contents: &Contents, pane: PaneId) -> Option<String> {
    text_in_the_box(contents, pane).or_else(|| contents.panes.get(&pane)?.selected_text())
}

pub(crate) fn text_in_the_box(contents: &Contents, pane: PaneId) -> Option<String> {
    let text = pane_box(contents, pane)?.selected_text()?;
    Some(text.to_owned())
}

pub(crate) fn box_has_the_keys(contents: &Contents, pane: PaneId) -> bool {
    pane_box(contents, pane).is_some_and(PaneBox::has_keys)
}

pub(crate) fn began_in_the_box(contents: &Contents, pane: PaneId) -> Option<usize> {
    pane_box(contents, pane).map(PaneBox::began)
}

fn pane_box(contents: &Contents, pane: PaneId) -> Option<&PaneBox> {
    contents.panes.get(&pane)?.pane_box()
}

pub(crate) fn deselect_the_box(contents: &mut Contents, pane: PaneId) -> bool {
    edit(contents, pane, PaneBox::deselect)
}

// While it has the keys: a caret put in a box that waits would be seen nowhere.
pub(crate) fn select_in_the_box(
    contents: &mut Contents,
    pane: PaneId,
    (from, to, by): (usize, usize, By),
) -> bool {
    edit(contents, pane, |pane_box| {
        pane_box.has_keys() && pane_box.select(from, to, by)
    })
}

pub(crate) fn cut_from_the_box(contents: &mut Contents, pane: PaneId) {
    let _drawn = edit(contents, pane, PaneBox::cut);
}

pub(crate) fn undo_in_the_box(contents: &mut Contents, pane: PaneId, undoing: Undoing) {
    let _drawn = edit(contents, pane, |pane_box| {
        pane_box.has_keys() && pane_box.undo(undoing)
    });
}

fn edit(contents: &mut Contents, pane: PaneId, edit: impl FnOnce(&mut PaneBox) -> bool) -> bool {
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.edit_the_box(edit))
}
