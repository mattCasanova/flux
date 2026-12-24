mod arcs;
mod blocks;
mod lines;

use flux_color::Color;
use flux_math::PixelSize;
use flux_math::num::f32_from_u32;

pub(crate) use self::arcs::Bend;
pub(crate) use self::blocks::{Block, Eighths};
pub(crate) use self::lines::{End, Line, Stroke, Way};
use crate::constants::{FIRST_BLOCK, FIRST_LINE, MOST_RULED_PARTS};
use crate::quad::{PixelRect, Shape};

// A rect of whole pixels inside a cell, counted from the cell's top
// left pixel (`right` and `bottom` are not in it), and how much of
// the text's color it is drawn in: all of it, or a shade's share. No
// two parts of a character share a pixel, so a color that is part
// clear is as clear where two strokes meet as along them. The one
// exception is a block of three quadrants in a cell one pixel wide or
// tall, where its two parts are on the same pixels. A part with a
// bend is not the whole of its rect but a round corner inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Part {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
    share: f32,
    bend: Option<Bend>,
}

// A part as a quad draws it, but for the atlas's white pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drawn {
    pub(crate) area: PixelRect,
    pub(crate) color: Color,
    pub(crate) shape: Shape,
    pub(crate) clip: PixelRect,
}

impl Part {
    const fn solid([left, right]: Run, [top, bottom]: Run) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
            share: 1.0,
            bend: None,
        }
    }

    const fn has_pixels(&self) -> bool {
        self.left < self.right && self.top < self.bottom
    }

    // In the cell whose top left is `corner`, in the text's color.
    pub(crate) fn drawn(self, corner: (f32, f32), text: Color) -> Drawn {
        let area = self.area(corner);
        let color = self.color(text);
        match self.bend {
            Some(bend) => bend.drawn(area, color),
            None => Drawn {
                area,
                color,
                shape: Shape::SQUARE,
                clip: PixelRect::EVERYWHERE,
            },
        }
    }

    // The cell's corner is on a whole pixel, so every edge is.
    fn area(self, (left, top): (f32, f32)) -> PixelRect {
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
    const fn color(self, text: Color) -> Color {
        text.with_alpha(text.a * self.share)
    }
}

pub(crate) type Parts = [Option<Part>; MOST_RULED_PARTS];

// A run of whole pixels along one side of a cell: from the first, up
// to and not including the second.
type Run = [u32; 2];

// The parts of a character whose whole meaning is "fill this part of
// the cell" or "a line to the cell's edge", or none for a character
// the font draws. The font's own pictures of them are the size of its
// ink and not of the cell: they leave a gap between two rows and a
// soft column between two cells, and in a cell three times a letter's
// height a block is a thin band.
pub(crate) fn parts(character: char, cell: PixelSize) -> Option<Parts> {
    let code = u32::from(character);
    let line = code.checked_sub(FIRST_LINE)?;
    match code.checked_sub(FIRST_BLOCK) {
        Some(block) => blocks::block(block, cell),
        None => lines::line(line, cell),
    }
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

// The `thick` pixels in the middle of a span, the odd one left after
// them, and no more than the span has. Every line across a cell is
// put there by this one rule, so it is on the pixels its neighbor's
// is.
const fn band(span: u32, thick: u32) -> Run {
    let start = span.saturating_sub(thick) / 2;
    let end = start + thick;
    [start, if end < span { end } else { span }]
}

#[cfg(test)]
pub(crate) mod tests {
    use flux_color::Color;
    use flux_math::PixelSize;

    use super::{Part, Run, band, cut, parts};
    use crate::constants::FIRST_BLOCK;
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

    // The runs of rows that `parts` cover in column `x`, those that
    // touch made one.
    pub(crate) fn rows_at(parts: &[Part], x: u32) -> Vec<Run> {
        let crossing = parts
            .iter()
            .filter(|part| (part.left..part.right).contains(&x));
        joined(crossing.map(|part| [part.top, part.bottom]))
    }

    pub(crate) fn columns_at(parts: &[Part], y: u32) -> Vec<Run> {
        let crossing = parts
            .iter()
            .filter(|part| (part.top..part.bottom).contains(&y));
        joined(crossing.map(|part| [part.left, part.right]))
    }

    fn joined(runs: impl Iterator<Item = Run>) -> Vec<Run> {
        let mut runs: Vec<Run> = runs.collect();
        runs.sort_unstable();
        let mut joined: Vec<Run> = Vec::new();
        for [start, end] in runs {
            match joined.last_mut() {
                Some(last) if start <= last[1] => last[1] = last[1].max(end),
                _ => joined.push([start, end]),
            }
        }
        joined
    }

    // Every character drawn by rule.
    pub(crate) fn ruled() -> impl Iterator<Item = char> {
        ('\u{2500}'..='\u{259f}').filter(|character| !"╱╲╳".contains(*character))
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
    fn a_band_is_in_the_middle_of_its_span_and_no_thicker_than_it() {
        assert_eq!(band(9, 1), [4, 5]);
        assert_eq!(band(9, 2), [3, 5]);
        assert_eq!(band(8, 1), [3, 4]);
        assert_eq!(band(2, 6), [0, 2]);
    }

    // The gap of a double line one pixel across is all it has.
    #[test]
    fn every_part_covers_a_pixel_inside_its_cell_at_a_share_of_its_color() {
        for cell in cells() {
            for character in ruled() {
                let parts = drawn(character, cell);
                let no_room = cell.width == 1 || cell.height == 1;
                let is_double = ('═'..='╬').contains(&character);
                assert!(
                    !parts.is_empty() || (is_double && no_room),
                    "{character} in {cell:?}"
                );
                for part in parts {
                    let inked = part.left < part.right && part.top < part.bottom;
                    let inside = part.right <= cell.width && part.bottom <= cell.height;
                    assert!(inked && inside, "{character} in {cell:?}: {part:?}");
                    assert!(part.share > 0.0 && part.share <= 1.0, "{part:?}");
                }
            }
        }
    }

    // An arc is one part, and one quad, which draws a pixel once. A
    // block of three quadrants needs two pixels each way to be two
    // parts.
    #[test]
    fn no_character_covers_a_pixel_twice() {
        for cell in cells() {
            for character in ruled() {
                let is_a_block = u32::from(character) >= FIRST_BLOCK;
                if is_a_block && (cell.width == 1 || cell.height == 1) {
                    continue;
                }
                let cover = coverage(&drawn(character, cell), cell);
                let once = cover.iter().flatten().all(|&count| count <= 1);
                assert!(once, "{character} in {cell:?}: {cover:?}");
            }
        }
    }

    // A letter, the three diagonals, a geometric shape, braille and a
    // Powerline arrow are the font's.
    #[test]
    fn the_lines_but_the_diagonals_and_the_blocks_are_drawn_by_rule_and_no_other_character() {
        let sizes = [cell(16, 33), cell(8, 17), cell(1, 1)];
        for size in sizes {
            for character in (0..=0x0010_ffff).filter_map(char::from_u32) {
                let by_rule = ('\u{2500}'..='\u{2570}').contains(&character)
                    || ('\u{2574}'..='\u{259f}').contains(&character);
                assert_eq!(parts(character, size).is_some(), by_rule, "{character:?}");
            }
        }
        for character in [
            'a', ' ', '\u{24ff}', '╱', '╲', '╳', '■', '\u{2800}', '\u{e0b0}',
        ] {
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
            bend: None,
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
            bend: None,
        };
        assert_eq!(part(1.0).color(text), text);
        assert_eq!(part(0.25).color(text), Color::new(1.0, 0.5, 0.0, 0.2));
    }
}
