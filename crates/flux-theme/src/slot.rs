use flux_color::Color;
use flux_file::{Change, NewValue};

use crate::constants::{ANSI_KEYS, BACKGROUND, CURSOR, FOREGROUND, INPUT_CURSOR, UI};
use crate::theme::Theme;
use crate::ui::UiColors;

// One color a theme sets, by its name: a key at the top of its file, or
// one under `[ui]`. Only this file makes one, so each names a color a
// theme has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Slot {
    key: &'static str,
    in_ui: bool,
}

const AT_THE_TOP: usize = 3 + ANSI_KEYS.len();

impl Slot {
    pub const BACKGROUND: Self = Self::at_the_top(BACKGROUND);
    pub const FOREGROUND: Self = Self::at_the_top(FOREGROUND);
    pub const CURSOR: Self = Self::at_the_top(CURSOR);
    pub const COUNT: usize = AT_THE_TOP + UiColors::NAMES.len();
    // In the order a theme file lists them: the old Flux's.
    pub const ALL: [Self; Self::COUNT] = all();

    const fn at_the_top(key: &'static str) -> Self {
        Self { key, in_ui: false }
    }

    // One of Flux's own colors, by its key under `[ui]`.
    #[must_use]
    pub fn ui(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|slot| slot.in_ui && slot.key == key)
    }

    // As the theme file spells it.
    #[must_use]
    pub const fn key(self) -> &'static str {
        self.key
    }

    // As a person reads it: "Bright black", "Tab focused bg".
    #[must_use]
    pub fn label(self) -> String {
        // Two are called `cursor`: the terminal's, and the one in Flux's
        // own fields.
        if self.in_ui && self.key == CURSOR {
            return INPUT_CURSOR.to_owned();
        }
        let words = self.key.replace('_', " ");
        let mut letters = words.chars();
        match letters.next() {
            Some(first) => first.to_uppercase().chain(letters).collect(),
            None => words,
        }
    }

    #[must_use]
    pub fn color_in(self, theme: &Theme) -> Color {
        let found = if self.in_ui {
            theme.ui.get(self.key)
        } else {
            match self.key {
                BACKGROUND => Some(theme.background),
                FOREGROUND => Some(theme.foreground),
                CURSOR => Some(theme.cursor),
                key => ANSI_KEYS
                    .iter()
                    .zip(theme.ansi)
                    .find(|(ansi, _)| **ansi == key)
                    .map(|(_, color)| color),
            }
        };
        found.unwrap_or_else(|| {
            log::error!("{self:?} is no color of a theme: it is shown as the theme's text color");
            theme.foreground
        })
    }

    // The line of a theme file that sets it.
    pub(crate) fn set_to(self, color: Color) -> Change {
        Change {
            table: self.in_ui.then_some(UI),
            key: self.key,
            to: NewValue::Text(color.to_hex()),
        }
    }
}

#[expect(
    clippy::indexing_slicing,
    reason = "run only to make a constant, where an index past the end fails the build"
)]
const fn all() -> [Slot; Slot::COUNT] {
    let mut all = [Slot::BACKGROUND; Slot::COUNT];
    all[1] = Slot::FOREGROUND;
    all[2] = Slot::CURSOR;
    let mut nth = 0;
    while nth < ANSI_KEYS.len() {
        all[3 + nth] = Slot::at_the_top(ANSI_KEYS[nth]);
        nth += 1;
    }
    nth = 0;
    while nth < UiColors::NAMES.len() {
        all[AT_THE_TOP + nth] = Slot {
            key: UiColors::NAMES[nth],
            in_ui: true,
        };
        nth += 1;
    }
    all
}
