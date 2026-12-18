//! `[scrollback]`: how much history is kept.

use serde::Deserialize;

/// `[scrollback]`: how much history is kept.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
pub struct ScrollbackConfig {
    /// Scrollback capacity in lines. 0 disables history entirely.
    #[serde(default = "default_scrollback_lines")]
    pub lines: usize,
}

const fn default_scrollback_lines() -> usize {
    10_000
}

impl Default for ScrollbackConfig {
    fn default() -> Self {
        Self {
            lines: default_scrollback_lines(),
        }
    }
}
