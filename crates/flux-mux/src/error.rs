use thiserror::Error;

use crate::constants::{MAX_PANES_PER_TAB, MAX_TABS};

// A new tab refused, and nothing changed: as many are open as may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("{MAX_TABS} tabs are open, the most there may be")]
pub struct TabsFull;

// A split refused, and nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum NoSplit {
    // No tab is open to split in.
    #[error("no tab is open to split")]
    NoTab,
    #[error("the tab has {MAX_PANES_PER_TAB} panes, the most one may have")]
    TabFull,
    // Each half of the pane in focus would be under a pane's floor.
    #[error("the pane in focus is too small to split")]
    TooSmall,
}
