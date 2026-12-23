use flux_font::{CellSize, Font, Measure};

use crate::constants::CELL;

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
