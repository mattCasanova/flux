use flux_marks::Nonce;
use flux_palette::Palette;

use crate::constants::SCROLLBACK_LINES;

// What a terminal is made with, besides its size: the colors its
// program is answered with when it asks what a color is, how many
// lines it keeps of what has left its screen's top, and what its shell
// signs its marks with, where it sends any. It is one
// value, so whoever starts a shell hands on one thing, and what a
// terminal comes to be made with later is a field and a method
// here and changes nobody on the way.
//
// There is no terminal without colors, so it is made of a palette.
// The rest is as the settings have it where their file says
// nothing, until it is set.
#[derive(Clone, Debug, PartialEq)]
pub struct TerminalSetup {
    pub(crate) palette: Palette,
    pub(crate) scrollback_lines: usize,
    pub(crate) nonce: Option<Nonce>,
}

impl TerminalSetup {
    #[must_use]
    pub const fn new(palette: Palette) -> Self {
        Self {
            palette,
            scrollback_lines: SCROLLBACK_LINES,
            nonce: None,
        }
    }

    // None keeps nothing: no line, and no part of a line still
    // being written.
    #[must_use]
    pub fn with_scrollback_lines(self, scrollback_lines: usize) -> Self {
        Self {
            scrollback_lines,
            ..self
        }
    }

    // The nonce its shell was started with. With none, no mark is
    // read, whatever is written: a shell Flux has no script for
    // signs nothing.
    #[must_use]
    pub fn with_nonce(self, nonce: Nonce) -> Self {
        Self {
            nonce: Some(nonce),
            ..self
        }
    }

    #[must_use]
    pub const fn palette(&self) -> &Palette {
        &self.palette
    }

    #[must_use]
    pub const fn scrollback_lines(&self) -> usize {
        self.scrollback_lines
    }
}
