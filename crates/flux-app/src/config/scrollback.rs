//! `[scrollback]`: how much history is kept, and the padding's tint
//! while the view is scrolled up into it.

use flux_types::{Color, UiColors};
use serde::Deserialize;

#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub(crate) struct ScrollbackConfig {
    /// Scrollback capacity in lines. 0 disables history entirely.
    #[serde(default = "default_scrollback_lines")]
    pub lines: usize,
    /// The padding's tint while scrolled up into history, a quiet cue
    /// that the view is not at the live tail: "theme" takes the
    /// theme's own (`scrolled_bg`), any "#rrggbb" pins that color.
    /// Unset, the padding never changes. See [`Self::tint`].
    #[serde(default)]
    pub scrolled_background: Option<String>,
}

const fn default_scrollback_lines() -> usize {
    10_000
}

impl Default for ScrollbackConfig {
    fn default() -> Self {
        Self {
            lines: default_scrollback_lines(),
            scrolled_background: None,
        }
    }
}

impl ScrollbackConfig {
    /// The padding's tint while scrolled up, under the chrome `ui`:
    /// none when unset; the theme's own when "theme"; the color a hex
    /// names. Anything else is warned of, naming it, and gives none.
    pub(crate) fn tint(&self, ui: &UiColors) -> Option<Color> {
        match self.scrolled_background.as_deref() {
            None => None,
            Some("theme") => Some(ui.scrolled_bg),
            Some(hex) => {
                let color = Color::from_hex(hex);
                if color.is_none() {
                    log::warn!("invalid [scrollback] scrolled_background {hex:?}");
                }
                color
            }
        }
    }
}
