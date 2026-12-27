use flux_math::PixelSize;

use crate::cell::CellSize;
use crate::constants::LINE_SPACING;

// A name for a family. The renderer maps it to the font it loads:
// `Ui` to that of Flux's own screens, `Mono` to the terminal's, which
// the settings name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Ui,
    Mono,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Semibold,
    Bold,
}

impl Weight {
    // How heavy a word is where the plain words are `plain`: a plain one
    // is as heavy as that, and one that stood out among them still does,
    // a step heavier, as far as bold goes.
    #[must_use]
    pub const fn among(self, plain: Self) -> Self {
        match (self, plain) {
            (Self::Regular, plain) => plain,
            (Self::Semibold, Self::Regular) => Self::Semibold,
            (Self::Semibold | Self::Bold, _) => Self::Bold,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slant {
    Upright,
    Italic,
}

// Which face, how large in points, how heavy and whether slanted. A
// header and a row are one face at two sizes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    pub face: Face,
    pub size: f32,
    pub weight: Weight,
    pub slant: Slant,
}

impl Font {
    // Flux's own screens are upright.
    #[must_use]
    pub const fn ui(size: f32, weight: Weight) -> Self {
        Self {
            face: Face::Ui,
            size,
            weight,
            slant: Slant::Upright,
        }
    }
}

// What the renderer is told of the terminal's font when it is made:
// the two things about `Face::Mono` that a `Font` does not hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerminalFace<'a> {
    pub family: &'a str,
    // A cell's height, as a multiple of the font's size.
    pub line_spacing: f32,
}

// Text is laid out before it is drawn, by views that cannot shape it,
// so they ask through this: how wide a line of text is, how tall its
// box is, and how large the terminal's cell is, all in points.
pub trait Measure: std::fmt::Debug {
    fn width(&self, content: &str, font: Font) -> f32;

    // Asked by size and not by `Font`: every weight and slant of a
    // monospace family is one width, and the font of Flux's own
    // screens has no cell to ask for.
    fn cell(&self, size: f32) -> CellSize;

    // Asked here and not of the `Font`: how far apart the terminal's
    // lines are is a setting, which a `Font` does not hold and the
    // cell does.
    fn line_height(&self, font: Font) -> f32 {
        match font.face {
            Face::Ui => font.size * LINE_SPACING,
            Face::Mono => self.cell(font.size).height,
        }
    }
}

// The terminal's cell in the whole pixels it is drawn with, at the
// scale of the moment: what a shell's PTY is told beside its columns
// and rows, and the one pixel value that leaves the renderer. It is
// a trait of its own and no part of `Measure`: a view is handed a
// `Measure` and works in points, so no view can ask for this.
pub trait CellPixels: std::fmt::Debug {
    fn cell_pixels(&self, size: f32) -> PixelSize;
}
