//! The colors of a theme that the settings page can change, by name.

use flux_types::{Color, ResolvedTheme, UiColors};

use super::ANSI_KEYS;

/// One color a theme sets: a key at the top of its file, or one
/// under `[ui]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    /// `background`, `foreground`, `cursor` and the sixteen numbered
    /// colors.
    Base(&'static str),
    /// A color of Flux's own chrome.
    Ui(&'static str),
}

impl Slot {
    /// Every slot, in the order a theme file lists them.
    #[must_use]
    pub fn all() -> Vec<Self> {
        ["background", "foreground", "cursor"]
            .into_iter()
            .chain(ANSI_KEYS)
            .map(Slot::Base)
            .chain(UiColors::NAMES.into_iter().map(Slot::Ui))
            .collect()
    }

    /// The key as the theme file spells it.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Base(key) | Self::Ui(key) => key,
        }
    }

    /// The key as a person reads it: "Bright black", "Tab focused bg".
    #[must_use]
    pub fn label(self) -> String {
        // Two slots are called `cursor`: the terminal's, and the one
        // in Flux's own input box and fields.
        if self == Self::Ui("cursor") {
            return "Input cursor".to_string();
        }
        let words = self.key().replace('_', " ");
        let mut letters = words.chars();
        match letters.next() {
            Some(first) => first.to_uppercase().chain(letters).collect(),
            None => words,
        }
    }

    /// The slot's color in `theme`. `None`, and an error in the log,
    /// for a slot whose key is no color of a theme: a bug in whatever
    /// made the slot.
    #[must_use]
    pub fn color_in(self, theme: &ResolvedTheme) -> Option<Color> {
        let color = match self {
            Self::Base("background") => Some(theme.background),
            Self::Base("foreground") => Some(theme.foreground),
            Self::Base("cursor") => Some(theme.cursor),
            Self::Base(key) => ANSI_KEYS
                .iter()
                .zip(&theme.ansi)
                .find(|(ansi, _)| **ansi == key)
                .map(|(_, color)| *color),
            Self::Ui(key) => theme.ui.get_by_name(key),
        };
        if color.is_none() {
            log::error!("{self:?} is not a color of a theme");
        }
        color
    }
}
