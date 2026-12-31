use crate::color::CellColor;
use crate::marks::{Mark, Marks};
use crate::underline::Underline;

// How a program asked for a cell to look, apart from the character
// in it: its two colors, its marks and the line under it. Whoever keeps text as a line
// and not as cells keeps one of these for each run of characters
// that look alike, and makes the cells again from it
// (`Cell::styled`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Style {
    foreground: CellColor,
    background: CellColor,
    marks: Marks,
    // A byte, none being a value no kind has: with it a cell is
    // fifteen bytes of its sixteen. Kept among the marks as a
    // number it measured no faster (2026-12-31).
    underline: Option<Underline>,
}

impl Style {
    // The default colors and no mark, as a constant: `default`
    // gives this one, so the two cannot come to differ.
    pub(crate) const PLAIN: Self = Self {
        foreground: CellColor::Default,
        background: CellColor::Default,
        marks: Marks::NONE,
        underline: None,
    };

    pub(crate) const fn with_foreground(self, foreground: CellColor) -> Self {
        Self { foreground, ..self }
    }

    pub(crate) const fn with_background(self, background: CellColor) -> Self {
        Self { background, ..self }
    }

    pub(crate) const fn with(self, mark: Mark) -> Self {
        Self {
            marks: self.marks.with(mark),
            ..self
        }
    }

    pub(crate) const fn with_underline(self, underline: Underline) -> Self {
        Self {
            underline: Some(underline),
            ..self
        }
    }

    #[must_use]
    pub const fn foreground(self) -> CellColor {
        self.foreground
    }

    #[must_use]
    pub const fn background(self) -> CellColor {
        self.background
    }

    #[must_use]
    pub const fn has(self, mark: Mark) -> bool {
        self.marks.has(mark)
    }

    #[must_use]
    pub const fn underline(self) -> Option<Underline> {
        self.underline
    }

    pub(crate) const fn marks(self) -> Marks {
        self.marks
    }
}

impl Default for Style {
    fn default() -> Self {
        Self::PLAIN
    }
}
