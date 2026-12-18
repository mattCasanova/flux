//! `[footer]`: the strip along the foot of each tab of panes.

use serde::Deserialize;

/// `[footer]`: the strip along the foot of each tab of panes.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
pub struct FooterConfig {
    /// Show the strip: the shell's folder, its git branch and how many files changed.
    ///
    /// Live: a save gives the room back to the panes, or takes it.
    #[serde(default = "super::default_true")]
    pub show: bool,
}

impl Default for FooterConfig {
    fn default() -> Self {
        Self { show: true }
    }
}
