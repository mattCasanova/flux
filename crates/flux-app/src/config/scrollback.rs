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

/// What `scrolled_background` asks for.
enum Asked<'a> {
    /// No tint: the key is left out.
    Nothing,
    /// The theme's own tint, whichever theme is on show.
    Theme,
    /// This color, under every theme.
    Fixed(Color),
    /// A value that is neither "theme" nor a color, as written.
    Neither(&'a str),
}

impl ScrollbackConfig {
    fn asked(&self) -> Asked<'_> {
        match self.scrolled_background.as_deref() {
            None => Asked::Nothing,
            Some("theme") => Asked::Theme,
            Some(hex) => match Color::from_hex(hex) {
                Some(color) => Asked::Fixed(color),
                None => Asked::Neither(hex),
            },
        }
    }

    /// The padding's tint while scrolled up, under the chrome `ui`:
    /// none when unset; the theme's own when "theme"; the color a hex
    /// names. None too for a value that is neither, which
    /// [`Self::say_if_neither`] warns of when the value is taken in.
    pub(crate) fn tint(&self, ui: &UiColors) -> Option<Color> {
        match self.asked() {
            Asked::Nothing | Asked::Neither(_) => None,
            Asked::Theme => Some(ui.scrolled_bg),
            Asked::Fixed(color) => Some(color),
        }
    }

    /// Warn, naming it, of a value that is neither "theme" nor a
    /// color. Asked once for each value taken in (at launch, and when
    /// a save changes it), not at every theme put on show.
    pub(crate) fn say_if_neither(&self) {
        if let Asked::Neither(value) = self.asked() {
            log::warn!("invalid [scrollback] scrolled_background {value:?}");
        }
    }
}
