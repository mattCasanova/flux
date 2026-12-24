use std::path::Path;

use super::Contents;
use crate::completion::{CompletionAsked, CompletionFound};

// What the Tabs pressed in the panes' boxes are waiting for.
pub(crate) fn to_ask(contents: &mut Contents) -> Vec<CompletionAsked> {
    let panes = contents.panes.iter_mut();
    let asked = panes.filter_map(|(pane, content)| {
        let (number, look) = content.completion_to_ask()?;
        Some(CompletionAsked {
            pane: *pane,
            number,
            look,
        })
    });
    asked.collect()
}

// True when what is drawn changed. The pane may have closed since.
pub(crate) fn hear(contents: &mut Contents, found: &CompletionFound, home: Option<&Path>) -> bool {
    let pane = found.asked.pane;
    let Some(content) = contents.panes.get_mut(&pane) else {
        log::debug!("{pane:?} is gone: what a Tab in it asked for is dropped");
        return false;
    };
    content.completion_is(found, home) && content.shown()
}
