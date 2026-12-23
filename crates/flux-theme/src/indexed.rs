use flux_color::Color;

use crate::constants::{CUBE_FIRST, CUBE_LEVELS, CUBE_SIDE, GRAY_DARKEST, GRAY_FIRST, GRAY_STEP};

// One of the 256 colors a program asks for by its number. The first
// sixteen are the theme's own. The rest are the same in every
// theme, and xterm's: a cube of six levels each of red, green and
// blue, red slowest, and then 24 grays. The old Flux's cube went by
// even steps of 51; xterm's levels are what every other terminal
// has and what a color scheme is written against.
#[expect(
    clippy::indexing_slicing,
    reason = "each index is under its table's length: the first by its arm's range, a level's by being under the cube's side"
)]
pub(crate) fn indexed(sixteen: &[Color; 16], index: u8) -> Color {
    match index {
        0..CUBE_FIRST => sixteen[usize::from(index)],
        CUBE_FIRST..GRAY_FIRST => {
            let at = index - CUBE_FIRST;
            let level = |step: u8| CUBE_LEVELS[usize::from(step)];
            Color::from_rgb(
                level(at / (CUBE_SIDE * CUBE_SIDE)),
                level(at / CUBE_SIDE % CUBE_SIDE),
                level(at % CUBE_SIDE),
            )
        }
        GRAY_FIRST..=u8::MAX => {
            let gray = GRAY_DARKEST + (index - GRAY_FIRST) * GRAY_STEP;
            Color::from_rgb(gray, gray, gray)
        }
    }
}
