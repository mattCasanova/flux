use std::fmt;

use flux_git::Totals;
use flux_mux::PaneId;
use flux_paneframe::HiddenBytes;

use crate::branches::BranchAsked;

// Who asks git how much is changed in a folder's repository, met at a
// trait as whoever looks branches up is, so a test starts no program. It is
// asked and does not answer: it never waits, and what git says comes
// later, as news.
pub trait EngineChanges: fmt::Debug {
    fn ask(&mut self, asked: ChangesAsked);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangesAsked {
    pub pane: PaneId,
    // Named from the root.
    pub folder: HiddenBytes,
}

// What is changed is asked for as often as the branch, and of the same
// folder: at each prompt drawn, and when its tab or the window comes to
// the front.
impl From<&BranchAsked> for ChangesAsked {
    fn from(asked: &BranchAsked) -> Self {
        Self {
            pane: asked.pane,
            folder: asked.folder.clone(),
        }
    }
}

// The answer says of which folder it is: by the time it comes its pane's
// shell may be in another, or have closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangesRead {
    pub pane: PaneId,
    pub folder: HiddenBytes,
    // None where the folder is in no repository, or git did not say.
    pub changes: Option<Totals>,
}
