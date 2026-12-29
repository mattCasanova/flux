use flux_mux::PaneId;

use super::Contents;
use crate::completion::{CompletionAsked, CompletionFound};
use crate::picking::{Offered, Pick};
use crate::typing::ReadBy;

// A Tab pressed before the shell said its folder is done now that it may
// have. True when what is drawn changed.
pub(crate) fn tabs_that_waited(contents: &mut Contents, by: ReadBy<'_>) -> bool {
    let panes = contents.panes.values_mut();
    panes.fold(false, |changed, content| {
        changed | content.tab_that_waited(by)
    })
}

// What the Tabs pressed in the panes' boxes are waiting for, and the presses
// on the strip at the window's foot.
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

// The pane may have closed since. A pane that is not shown says nothing on
// screen: its button was pressed in a tab that is in front no more.
pub(crate) fn hear(
    contents: &mut Contents,
    found: &CompletionFound,
    by: ReadBy<'_>,
) -> Offered<bool> {
    let pane = found.asked.pane;
    let Some(content) = contents.panes.get_mut(&pane) else {
        log::debug!("{pane:?} is gone: what a Tab in it asked for is dropped");
        return Offered::default();
    };
    let Offered { new, refused } = content.completion_is(found, by);
    let shown = content.shown();
    Offered {
        new: new && shown,
        refused: refused.filter(|_| shown),
    }
}

// A press on a button of the strip, which says the pane in focus. A settings
// page has no strip to press.
pub(crate) fn offer(
    contents: &mut Contents,
    pane: PaneId,
    pick: Pick,
    by: ReadBy<'_>,
) -> Offered<bool> {
    if contents.pages.contains_key(&pane) {
        return Offered::default();
    }
    let content = contents.panes.get_mut(&pane);
    content.map_or_default(|content| content.offer(pick, by))
}
