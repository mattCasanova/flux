use std::fmt;

use flux_git::Totals;
use flux_mux::PaneId;
use flux_paneframe::{BlockId, Changed, ChangesTold, HiddenBytes};

use crate::branches::BranchAsked;

// Who asks git how much is changed in a folder's repository, met at a
// trait as whoever looks branches up is, so a test starts no program. It is
// asked and does not answer: it never waits, and what git says comes
// later, as news.
pub trait EngineChanges: fmt::Debug {
    fn ask(&mut self, asked: ChangesAsked);
}

// The answer is for this prompt, as a branch's is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangesAsked {
    pub pane: PaneId,
    pub prompt: BlockId,
    // Named from the root.
    pub folder: HiddenBytes,
}

// What is changed is asked for as often as the branch, and of the same
// prompt and folder: at each prompt drawn, and when its tab or the window
// comes to the front.
impl From<&BranchAsked> for ChangesAsked {
    fn from(asked: &BranchAsked) -> Self {
        Self {
            pane: asked.pane,
            prompt: asked.prompt,
            folder: asked.folder.clone(),
        }
    }
}

// It says of which prompt and folder it is: by the time it comes the pane's
// shell may be in another, or have closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangesRead {
    pub pane: PaneId,
    pub told: ChangesTold,
}

// git's own count as plain numbers: nothing past whoever asks git names a
// type of git's.
pub(crate) const fn changed(totals: Totals) -> Changed {
    Changed {
        files: totals.files,
        added: totals.added,
        removed: totals.removed,
        and_more: totals.is_short,
    }
}
