use crate::constants::XTERM_SIXTEEN;
use crate::indexed::indexed;
use flux_color::Color;

// The colors a program on a terminal can ask for, and ask what they
// are: the default text and what is behind it, the cursor, and the
// first sixteen of the 256. It is what a shell's side is handed of
// a theme, and no more: whoever answers a program names no theme,
// with its file and its chrome. A value: a theme makes one, and a
// test makes one by hand.
#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    foreground: Color,
    background: Color,
    cursor: Color,
    sixteen: [Color; 16],
}

impl Palette {
    // The two colors there is no palette without, and the rest as
    // nobody set them: a cursor in the text's color, which is what a
    // theme whose file names no cursor has, and xterm's own sixteen,
    // as the rest of the 256 are xterm's in every palette. A theme
    // sets both, so neither stands in for a theme's color unseen: a
    // test of `flux-theme` holds its palette to its own four.
    #[must_use]
    pub const fn new(foreground: Color, background: Color) -> Self {
        Self {
            foreground,
            background,
            cursor: foreground,
            sixteen: XTERM_SIXTEEN,
        }
    }

    #[must_use]
    pub const fn with_cursor(self, cursor: Color) -> Self {
        Self { cursor, ..self }
    }

    #[must_use]
    pub const fn with_sixteen(self, sixteen: [Color; 16]) -> Self {
        Self { sixteen, ..self }
    }

    #[must_use]
    pub const fn foreground(&self) -> Color {
        self.foreground
    }

    #[must_use]
    pub const fn background(&self) -> Color {
        self.background
    }

    #[must_use]
    pub const fn cursor(&self) -> Color {
        self.cursor
    }

    #[must_use]
    pub const fn sixteen(&self) -> &[Color; 16] {
        &self.sixteen
    }

    // One of the 256 by its number, by the one table a cell is
    // drawn by.
    #[must_use]
    pub fn indexed(&self, index: u8) -> Color {
        indexed(&self.sixteen, index)
    }
}
