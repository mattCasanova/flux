use thiserror::Error;

use crate::constants::{MAX_PANES_PER_TAB, MAX_TABS, RATIO_RANGE};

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

// A picture of the tabs that none can be built from. A tab and a pane
// are held as the picture counts them, from none, and said as a person
// counts them, from one.
#[derive(Clone, Copy, Debug, PartialEq, Error)]
pub enum BadLayout {
    #[error("it has no tabs")]
    NoTabs,
    #[error("it has {tabs} tabs, and the most there may be is {MAX_TABS}")]
    TooManyTabs { tabs: usize },
    #[error("it has tab {} in front, and only {tabs} tabs", .current + 1)]
    NoSuchTab { current: usize, tabs: usize },
    #[error("tab {} has more than {MAX_PANES_PER_TAB} panes, the most one may have", .tab + 1)]
    TooManyPanes { tab: usize },
    #[error("tab {} has the focus on pane {}, and only {panes} panes", .tab + 1, .focus + 1)]
    NoSuchPane {
        tab: usize,
        focus: usize,
        panes: usize,
    },
    #[error(
        "tab {} has a split whose first side takes {ratio} of its room, which must be from {} to {}",
        .tab + 1,
        RATIO_RANGE.0,
        RATIO_RANGE.1
    )]
    BadShare { tab: usize, ratio: f32 },
}
