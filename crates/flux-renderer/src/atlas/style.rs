//! `GlyphStyle` — one of four independently-cached glyph styles
//! (Regular, Bold, Italic, `BoldItalic`). Used as an index into the
//! per-style arrays on `GlyphAtlas`.

/// One of the four glyph styles we cache independently. Keyed as a
/// `usize` so it can index directly into the atlas' per-style slot arrays.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[repr(usize)]
pub enum GlyphStyle {
    /// Neither bold nor italic.
    Regular = 0,
    /// Bold, upright.
    Bold = 1,
    /// Italic, regular weight.
    Italic = 2,
    /// Bold and italic.
    BoldItalic = 3,
}

pub(crate) const STYLE_COUNT: usize = 4;

impl GlyphStyle {
    /// All four styles in the canonical order matching `GlyphStyle as usize`.
    pub const ALL: [Self; 4] = [Self::Regular, Self::Bold, Self::Italic, Self::BoldItalic];

    /// The style for a cell that is or is not bold, and is or is not italic.
    #[must_use]
    pub const fn from_flags(bold: bool, italic: bool) -> Self {
        match (bold, italic) {
            (false, false) => Self::Regular,
            (true, false) => Self::Bold,
            (false, true) => Self::Italic,
            (true, true) => Self::BoldItalic,
        }
    }

    /// This style's slot among four, one per style in the order of
    /// [`Self::ALL`].
    pub(crate) const fn slot<T>(self, slots: &[T; STYLE_COUNT]) -> &T {
        let [regular, bold, italic, bold_italic] = slots;
        match self {
            Self::Regular => regular,
            Self::Bold => bold,
            Self::Italic => italic,
            Self::BoldItalic => bold_italic,
        }
    }

    /// As [`Self::slot`], to write to.
    pub(crate) const fn slot_mut<T>(self, slots: &mut [T; STYLE_COUNT]) -> &mut T {
        let [regular, bold, italic, bold_italic] = slots;
        match self {
            Self::Regular => regular,
            Self::Bold => bold,
            Self::Italic => italic,
            Self::BoldItalic => bold_italic,
        }
    }

    /// Whether the style is bold (`Bold` or `BoldItalic`).
    #[must_use]
    pub const fn is_bold(self) -> bool {
        matches!(self, Self::Bold | Self::BoldItalic)
    }

    /// Whether the style is italic (`Italic` or `BoldItalic`).
    #[must_use]
    pub const fn is_italic(self) -> bool {
        matches!(self, Self::Italic | Self::BoldItalic)
    }
}
