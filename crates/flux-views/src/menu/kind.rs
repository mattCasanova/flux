use flux_color::Color;
use flux_font::{Face, Font, Slant, Weight};
use flux_theme::UiColors;

use super::{MenuKind, MenuSearch, MenuTone};
use crate::constants::TEXT_SIZE;

// A name is what will be typed, so it is in the terminal's face.
pub(super) const NAME: Font = Font {
    face: Face::Mono,
    size: TEXT_SIZE,
    weight: Weight::Regular,
    slant: Slant::Upright,
};
const TYPED: Font = Font {
    weight: Weight::Bold,
    ..NAME
};
pub(super) const SAYS: Font = Font::ui(TEXT_SIZE, Weight::Regular);
// A thing to pick that is never typed is in the face of Flux's own words.
const CHOICE: Font = Font::ui(TEXT_SIZE, Weight::Regular);

impl<'a> MenuKind<'a> {
    // Its title, for the line over its rows, the keys for the line under
    // them, and what the rows are searched for: those two lines are there
    // with no row too. None of a kind that has neither line.
    pub(super) const fn lines(self) -> Option<(&'a str, &'static str, Option<MenuSearch<'a>>)> {
        match self {
            Self::Names | Self::Hung | Self::OfAThing => None,
            Self::Titled {
                title,
                keys,
                search,
            } => Some((title, keys, search)),
            Self::Choices {
                title,
                keys,
                search,
            } => Some((title, keys, Some(search))),
            Self::Searched { keys, search } => Some(("", keys, Some(search))),
        }
    }

    // The faces of a row's name: of what of it was typed, and of the rest.
    pub(super) const fn faces(self) -> (Font, Font) {
        match self {
            Self::Names | Self::Titled { .. } => (TYPED, NAME),
            Self::Hung | Self::OfAThing | Self::Searched { .. } | Self::Choices { .. } => {
                (CHOICE, CHOICE)
            }
        }
    }
}

impl MenuTone {
    pub(super) const fn color(self, ui: &UiColors) -> Color {
        match self {
            Self::Plain => ui.popup_file,
            Self::Folder => ui.popup_directory,
            Self::Link => ui.popup_symlink,
            Self::Current => ui.accent,
        }
    }
}
