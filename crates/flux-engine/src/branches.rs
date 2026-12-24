use std::fmt;

use flux_mux::PaneId;
use flux_paneframe::{BlockId, BranchTold, HiddenBytes};

// Who looks up the branch a prompt was drawn on, met at a trait as the
// clipboard is, so a test asks no disk. It is asked and does not answer:
// it never waits, and what it finds comes later, as news.
pub trait EngineBranches: fmt::Debug {
    fn ask(&mut self, asked: BranchAsked);
}

// The answer is for this prompt and no other: by the time it comes its
// pane may be at another, or have closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchAsked {
    pub pane: PaneId,
    pub prompt: BlockId,
    // Named from the root.
    pub folder: HiddenBytes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchRead {
    pub pane: PaneId,
    pub told: BranchTold,
}
