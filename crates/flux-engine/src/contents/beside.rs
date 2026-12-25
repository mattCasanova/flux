use std::path::Path;

use flux_history::History;
use flux_mux::PaneId;

use super::Contents;
use crate::paths::{PathsAsked, PathsFound};

// What the box of the pane that has the keyboard shows beside its text. True
// when that is another.
pub(crate) fn look(
    contents: &mut Contents,
    pane: PaneId,
    history: &History,
    home: Option<&Path>,
) -> bool {
    let content = contents.panes.get_mut(&pane);
    content.is_some_and(|content| content.looks_beside(history, home))
}

pub(crate) fn to_ask(contents: &mut Contents, pane: PaneId) -> Option<PathsAsked> {
    let pane_box = contents.panes.get_mut(&pane)?.pane_box_mut()?;
    let paths = pane_box.paths_to_ask();
    (!paths.is_empty()).then_some(PathsAsked { pane, paths })
}

// The pane may have closed since.
pub(crate) fn hear(contents: &mut Contents, found: PathsFound) {
    let content = contents.panes.get_mut(&found.asked.pane);
    if let Some(pane_box) = content.and_then(|content| content.pane_box_mut()) {
        pane_box.paths_are(found);
    }
}
