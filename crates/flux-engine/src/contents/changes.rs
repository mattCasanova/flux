use super::Contents;
use crate::changes::ChangesRead;

// True when what is drawn changed. The pane may have closed since.
pub(crate) fn hear(contents: &mut Contents, read: ChangesRead) -> bool {
    let Some(content) = contents.panes.get_mut(&read.pane) else {
        log::debug!(
            "{:?} is gone: what git said is changed for it is dropped",
            read.pane
        );
        return false;
    };
    content.changes_are(read) && content.shown()
}
