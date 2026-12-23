use flux_font::{CellPixels, CellSize, Font, Measure};
use flux_math::PixelSize;

use crate::constants::{CELL, CELL_PIXELS};

// Made up, so a test knows every width without a font: each
// character is as wide as half the font's size, and the terminal's
// cell is `CELL` at any size.
#[derive(Clone, Copy, Debug)]
pub struct HalfItsSize;

impl Measure for HalfItsSize {
    fn width(&self, content: &str, font: Font) -> f32 {
        let count = u16::try_from(content.chars().count()).unwrap_or(u16::MAX);
        f32::from(count) * font.size / 2.0
    }

    fn cell(&self, _size: f32) -> CellSize {
        CELL
    }
}

// Its cell as a plain screen has it, a pixel a point.
impl CellPixels for HalfItsSize {
    fn cell_pixels(&self, _size: f32) -> PixelSize {
        CELL_PIXELS
    }
}

// `HalfItsSize` with the cell a test gives it: what a window moved to
// a screen of another scale hands the views, where the cell is not
// the same number of points.
#[derive(Clone, Copy, Debug)]
pub struct WithCell(pub CellSize);

impl Measure for WithCell {
    fn width(&self, content: &str, font: Font) -> f32 {
        HalfItsSize.width(content, font)
    }

    fn cell(&self, _size: f32) -> CellSize {
        self.0
    }
}

// The cell in pixels a test gives it, whatever the size asked for:
// what a shell's PTY is told a cell is on a screen of another scale,
// where the cell in points may be the same and its pixels are not.
#[derive(Clone, Copy, Debug)]
pub struct WithPixels(pub PixelSize);

impl CellPixels for WithPixels {
    fn cell_pixels(&self, _size: f32) -> PixelSize {
        self.0
    }
}
