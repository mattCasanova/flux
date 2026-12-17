//! Block elements (U+2580 to U+259F): eighths, halves, quadrants and
//! the three shades, each one rectangle or two, cut from the span in
//! eighths.

use super::{Shape, Shapes, piece};
use flux_types::num;

/// The first block element, `▀`.
pub(super) const FIRST: u32 = 0x2580;

/// A rectangle in eighths of the span: its columns from and to, then
/// its rows from and to.
type Eighths = [u32; 4];

const WHOLE: Eighths = [0, 8, 0, 8];
const UPPER_HALF: Eighths = [0, 8, 0, 4];
const LEFT_HALF: Eighths = [0, 4, 0, 8];
const RIGHT_HALF: Eighths = [4, 8, 0, 8];
const UPPER_LEFT: Eighths = [0, 4, 0, 4];
const UPPER_RIGHT: Eighths = [4, 8, 0, 4];
const LOWER_LEFT: Eighths = [0, 4, 4, 8];
const LOWER_RIGHT: Eighths = [4, 8, 4, 8];

/// One block element: its rectangles, and the share of the text color
/// they are drawn in.
#[derive(Clone, Copy)]
struct Block {
    parts: &'static [Eighths],
    share: f32,
}

/// Rectangles in the full text color.
const fn ink(parts: &'static [Eighths]) -> Block {
    Block { parts, share: 1.0 }
}

/// The whole span at `share` of the text color.
const fn shade(share: f32) -> Block {
    Block {
        parts: &[WHOLE],
        share,
    }
}

/// Every block element, in order from `▀`.
const BLOCKS: [Block; 32] = [
    ink(&[UPPER_HALF]),              // ▀
    ink(&[[0, 8, 7, 8]]),            // ▁ lower one eighth
    ink(&[[0, 8, 6, 8]]),            // ▂
    ink(&[[0, 8, 5, 8]]),            // ▃
    ink(&[[0, 8, 4, 8]]),            // ▄ lower half
    ink(&[[0, 8, 3, 8]]),            // ▅
    ink(&[[0, 8, 2, 8]]),            // ▆
    ink(&[[0, 8, 1, 8]]),            // ▇
    ink(&[WHOLE]),                   // █
    ink(&[[0, 7, 0, 8]]),            // ▉ left seven eighths
    ink(&[[0, 6, 0, 8]]),            // ▊
    ink(&[[0, 5, 0, 8]]),            // ▋
    ink(&[LEFT_HALF]),               // ▌
    ink(&[[0, 3, 0, 8]]),            // ▍
    ink(&[[0, 2, 0, 8]]),            // ▎
    ink(&[[0, 1, 0, 8]]),            // ▏ left one eighth
    ink(&[RIGHT_HALF]),              // ▐
    shade(0.25),                     // ░
    shade(0.5),                      // ▒
    shade(0.75),                     // ▓
    ink(&[[0, 8, 0, 1]]),            // ▔ upper one eighth
    ink(&[[7, 8, 0, 8]]),            // ▕ right one eighth
    ink(&[LOWER_LEFT]),              // ▖
    ink(&[LOWER_RIGHT]),             // ▗
    ink(&[UPPER_LEFT]),              // ▘
    ink(&[LEFT_HALF, LOWER_RIGHT]),  // ▙
    ink(&[UPPER_LEFT, LOWER_RIGHT]), // ▚
    ink(&[UPPER_HALF, LOWER_LEFT]),  // ▛
    ink(&[UPPER_HALF, LOWER_RIGHT]), // ▜
    ink(&[UPPER_RIGHT]),             // ▝
    ink(&[UPPER_RIGHT, LOWER_LEFT]), // ▞
    ink(&[RIGHT_HALF, LOWER_LEFT]),  // ▟
];

/// The shapes of block element `index` (counted from `▀`) in a span
/// of `span` (width, height) pixels; `None` past the last.
pub(super) fn block(index: u32, span: [u32; 2]) -> Option<Shapes> {
    let block = BLOCKS.get(num::usize_from_u32(index))?;
    let [width, height] = span;
    let shape = |part: &Eighths| {
        let [left, right, top, bottom] = *part;
        let [left, right] = piece(left, right, 8, width);
        let [top, bottom] = piece(top, bottom, 8, height);
        Shape {
            left,
            right,
            top,
            bottom,
            share: block.share,
        }
    };
    Some(std::array::from_fn(|i| block.parts.get(i).map(shape)))
}
