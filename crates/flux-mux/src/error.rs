use std::error::Error;
use std::fmt;

use crate::constants::MAX_TABS;

// A new tab refused, and nothing changed: as many are open as may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabsFull;

impl fmt::Display for TabsFull {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{MAX_TABS} tabs are open, the most there may be")
    }
}

impl Error for TabsFull {}

#[cfg(test)]
mod tests {
    use super::TabsFull;

    #[test]
    fn a_full_mux_says_how_many_tabs_there_may_be() {
        assert_eq!(
            TabsFull.to_string(),
            "64 tabs are open, the most there may be"
        );
    }
}
