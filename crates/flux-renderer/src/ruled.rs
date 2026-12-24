mod blocks;

use flux_color::Color;
use flux_math::PixelSize;
use flux_math::num::f32_from_u32;

pub(crate) use self::blocks::{Block, Eighths};
use crate::constants::{FIRST_BLOCK, MOST_RULED_PARTS};
use crate::quad::PixelRect;

// A rect of whole pixels inside a cell, counted from the cell's top
// left pixel (`right` and `bottom` are not in it), and how much of
// the text's color it is drawn in: all of it, or a shade's share.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part {
    pub(crate) left: u32,
    pub(crate) top: u32,
    pub(crate) right: u32,
    pub(crate) bottom: u32,
    pub(crate) share: f32,
}

impl Part {
    // The cell's corner is on a whole pixel, so every edge is.
    pub(crate) fn area(self, (left, top): (f32, f32)) -> PixelRect {
        PixelRect {
            left: left + f32_from_u32(self.left),
            top: top + f32_from_u32(self.top),
            right: left + f32_from_u32(self.right),
            bottom: top + f32_from_u32(self.bottom),
        }
    }

    // A shade is the text's color part clear, and the GPU lays it
    // over whatever is drawn behind its cell: a cell here is not told
    // that color. The frame blends on the numbers a color is written
    // in, so the sum is the one the old Flux made of the two colors
    // itself.
    pub(crate) const fn color(self, text: Color) -> Color {
        text.with_alpha(text.a * self.share)
    }
}

pub(crate) type Parts = [Option<Part>; MOST_RULED_PARTS];

// A run of whole pixels along one side of a cell: from the first, up
// to and not including the second.
type Run = [u32; 2];

// The rects of a character whose whole meaning is "fill this part of
// the cell", or none for a character the font draws. The font's own
// pictures of them are the size of its ink and not of the cell: they
// leave a gap between two rows and a soft column between two cells,
// and in a cell three times a letter's height each is a thin band.
pub(crate) fn parts(character: char, cell: PixelSize) -> Option<Parts> {
    let block = u32::from(character).checked_sub(FIRST_BLOCK)?;
    blocks::block(block, cell)
}

// Where piece `i` of `parts` equal pieces of `span` pixels begins,
// and piece `i - 1` ends, the fraction dropped: `i * span / parts`,
// summed so that no span is too long to multiply. Every split of a
// cell is made here, so the fourth eighth and the half are one pixel,
// and the pieces add up to the span with no gap and no overlap.
const fn cut(i: u32, parts: u32, span: u32) -> u32 {
    span / parts * i + span % parts * i / parts
}

// Pieces `from` up to `to`, and never empty: a piece the cut leaves
// no pixel (the first eighth of a cell under 8 pixels) keeps the
// pixel it starts on, which is inside the span, as a cell is a pixel
// at least each way (`cell.rs`).
const fn piece(from: u32, to: u32, parts: u32, span: u32) -> Run {
    let start = cut(from, parts, span);
    let end = cut(to, parts, span);
    [start, if end > start { end } else { start + 1 }]
}

#[cfg(test)]
pub(crate) mod tests {
    use flux_color::Color;
    use flux_math::PixelSize;

    use super::{Part, cut, parts};
    use crate::quad::PixelRect;

    pub(crate) const fn cell(width: u32, height: u32) -> PixelSize {
        PixelSize { width, height }
    }

    // Each axis by itself, as a cell's columns and its rows are cut
    // apart. At a scale of 2 the last are about text of 33 points, and
    // of 16 with lines three times that apart: the settings allow
    // larger, and the cut's own test goes on past them.
    pub(crate) fn cells() -> impl Iterator<Item = PixelSize> {
        let widths = (1..=40).map(|width| cell(width, 17));
        widths.chain((1..=100).map(|height| cell(8, height)))
    }

    #[track_caller]
    pub(crate) fn drawn(character: char, cell: PixelSize) -> Vec<Part> {
        let Some(parts) = parts(character, cell) else {
            panic!("{character} is drawn by rule");
        };
        parts.into_iter().flatten().collect()
    }

    // How many of `parts` cover each pixel of the cell, row by row.
    pub(crate) fn coverage(parts: &[Part], cell: PixelSize) -> Vec<Vec<usize>> {
        let covers = |part: &&Part, x: u32, y: u32| {
            (part.left..part.right).contains(&x) && (part.top..part.bottom).contains(&y)
        };
        let count = |x: u32, y: u32| parts.iter().filter(|part| covers(part, x, y)).count();
        (0..cell.height)
            .map(|y| (0..cell.width).map(|x| count(x, y)).collect())
            .collect()
    }

    #[test]
    fn the_cut_is_i_spans_over_parts_with_the_fraction_dropped() {
        for span in 0..=200 {
            for parts in [2, 8] {
                for i in 0..=parts {
                    assert_eq!(cut(i, parts, span), i * span / parts, "{i} of {parts}");
                }
            }
        }
        assert_eq!(cut(4, 8, u32::MAX), u32::MAX / 2);
        assert_eq!(cut(8, 8, u32::MAX), u32::MAX);
    }

    #[test]
    fn every_part_covers_a_pixel_inside_its_cell_at_a_share_of_its_color() {
        for cell in cells() {
            for character in '\u{2580}'..='\u{259f}' {
                let parts = drawn(character, cell);
                assert!(!parts.is_empty(), "{character} in {cell:?}");
                for part in parts {
                    let inked = part.left < part.right && part.top < part.bottom;
                    let inside = part.right <= cell.width && part.bottom <= cell.height;
                    assert!(inked && inside, "{character} in {cell:?}: {part:?}");
                    assert!(part.share > 0.0 && part.share <= 1.0, "{part:?}");
                }
            }
        }
    }

    // A letter, a box drawing line, the three diagonals among them, a
    // geometric shape, braille and a Powerline arrow are the font's.
    #[test]
    fn the_block_elements_are_drawn_by_rule_and_no_other_character() {
        let sizes = [cell(16, 33), cell(8, 17), cell(1, 1)];
        for size in sizes {
            for character in (0..=0x0010_ffff).filter_map(char::from_u32) {
                let is_a_block = ('\u{2580}'..='\u{259f}').contains(&character);
                assert_eq!(
                    parts(character, size).is_some(),
                    is_a_block,
                    "{character:?}"
                );
            }
        }
        for character in ['a', ' ', '─', '╳', '\u{257f}', '■', '\u{2800}', '\u{e0b0}'] {
            assert_eq!(parts(character, cell(16, 33)), None, "{character:?}");
        }
    }

    #[test]
    fn a_part_s_area_is_its_pixels_from_its_cell_s_corner() {
        let part = Part {
            left: 4,
            top: 0,
            right: 8,
            bottom: 17,
            share: 1.0,
        };
        assert_eq!(
            part.area((56.0, 106.0)),
            PixelRect {
                left: 60.0,
                top: 106.0,
                right: 64.0,
                bottom: 123.0,
            }
        );
    }

    #[test]
    fn a_part_s_color_is_the_text_s_as_clear_as_its_share() {
        let text = Color::new(1.0, 0.5, 0.0, 0.8);
        let part = |share| Part {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
            share,
        };
        assert_eq!(part(1.0).color(text), text);
        assert_eq!(part(0.25).color(text), Color::new(1.0, 0.5, 0.0, 0.2));
    }
}
