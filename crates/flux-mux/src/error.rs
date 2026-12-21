use std::error::Error;
use std::fmt;

use crate::constants::{MAX_PANES_PER_TAB, MAX_TABS};

// A new tab refused, and nothing changed: as many are open as may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabsFull;

impl fmt::Display for TabsFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{MAX_TABS} tabs are open, the most there may be")
    }
}

impl Error for TabsFull {}

// A split refused, and nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoSplit {
    // No tab is open to split in.
    NoTab,
    TabFull,
    // Each half of the pane in focus would be under a pane's floor.
    TooSmall,
}

impl fmt::Display for NoSplit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoTab => write!(f, "no tab is open to split"),
            Self::TabFull => write!(
                f,
                "the tab has {MAX_PANES_PER_TAB} panes, the most one may have"
            ),
            Self::TooSmall => write!(f, "the pane in focus is too small to split"),
        }
    }
}

impl Error for NoSplit {}

#[cfg(test)]
mod tests {
    use super::{NoSplit, TabsFull};

    #[test]
    fn a_split_refused_says_why() {
        assert_eq!(NoSplit::NoTab.to_string(), "no tab is open to split");
        assert_eq!(
            NoSplit::TabFull.to_string(),
            "the tab has 32 panes, the most one may have"
        );
        assert_eq!(
            NoSplit::TooSmall.to_string(),
            "the pane in focus is too small to split"
        );
    }

    #[test]
    fn a_full_mux_says_how_many_tabs_there_may_be() {
        assert_eq!(
            TabsFull.to_string(),
            "64 tabs are open, the most there may be"
        );
    }
}
