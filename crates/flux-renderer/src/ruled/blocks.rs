use flux_math::PixelSize;
use flux_math::num::usize_from_u32;

use super::{Part, Parts, piece};
use crate::constants::{BLOCK_PIECES, BLOCKS};

// A rect in eighths of the cell: its columns from and to, then its
// rows from and to.
pub(crate) type Eighths = [u32; 4];

// One block element: the rects it fills, and how much of the text's
// color they are drawn in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Block {
    rects: &'static [Eighths],
    share: f32,
}

impl Block {
    pub(crate) const fn ink(rects: &'static [Eighths]) -> Self {
        Self { rects, share: 1.0 }
    }

    // Its share of the color in every pixel, and not some of the
    // pixels in all of it, as a font's dots are, which two cells side
    // by side never line up.
    pub(crate) const fn shade(rects: &'static [Eighths], share: f32) -> Self {
        Self { rects, share }
    }
}

// The parts of block element `index`, counted from the first, in a
// cell of `cell` pixels; none past the last.
pub(super) fn block(index: u32, cell: PixelSize) -> Option<Parts> {
    let block = BLOCKS.get(usize_from_u32(index))?;
    let part = |rect: &Eighths| {
        let [left, right, top, bottom] = *rect;
        let [left, right] = piece(left, right, BLOCK_PIECES, cell.width);
        let [top, bottom] = piece(top, bottom, BLOCK_PIECES, cell.height);
        Part {
            left,
            top,
            right,
            bottom,
            share: block.share,
        }
    };
    Some(std::array::from_fn(|at| block.rects.get(at).map(part)))
}

#[cfg(test)]
mod tests {
    use flux_math::PixelSize;

    use crate::constants::{BLOCKS, MOST_RULED_PARTS};
    use crate::ruled::tests::{cell, cells, coverage, drawn};

    // The parts of `characters` together cover every pixel of the
    // cell once: no gap, no overlap.
    #[track_caller]
    fn tile(characters: &str, cell: PixelSize) {
        let parts: Vec<_> = characters
            .chars()
            .flat_map(|character| drawn(character, cell))
            .collect();
        let cover = coverage(&parts, cell);
        let once = cover.iter().flatten().all(|&count| count == 1);
        assert!(once, "{characters} in {cell:?}: {cover:?}");
    }

    #[test]
    fn no_block_has_more_rects_than_a_character_has_parts() {
        for (index, block) in BLOCKS.iter().enumerate() {
            let rects = block.rects.len();
            assert!((1..=MOST_RULED_PARTS).contains(&rects), "block {index}");
        }
    }

    // A half is the fourth eighth: 8 of 17 pixels, not 9. A build
    // that rounds each piece, or halves the cell by rounding, is a
    // pixel off at 17, 19 and 23.
    #[test]
    fn the_eighths_are_cut_by_one_rule() {
        let heights = [
            (17, [0, 2, 4, 6, 8, 10, 12, 14, 17]),
            (19, [0, 2, 4, 7, 9, 11, 14, 16, 19]),
            (23, [0, 2, 5, 8, 11, 14, 17, 20, 23]),
        ];
        for (height, edges) in heights {
            let top = |character| drawn(character, cell(10, height))[0].top;
            let tops: Vec<u32> = "█▇▆▅▄▃▂▁".chars().map(top).collect();
            assert_eq!(tops, edges[..8], "height {height}");
            let bottom = |character| drawn(character, cell(10, height))[0].bottom;
            assert_eq!(bottom('▀'), edges[4], "▀ at {height}");
            assert_eq!(top('▄'), edges[4], "▄ at {height}");
            assert_eq!(bottom('▔'), edges[1], "▔ at {height}");
        }
        // At 7 the cut leaves `▏` no pixel, and it keeps its first.
        let widths = [
            (7, [0, 1, 1, 2, 3, 4, 5, 6, 7]),
            (9, [0, 1, 2, 3, 4, 5, 6, 7, 9]),
            (11, [0, 1, 2, 4, 5, 6, 8, 9, 11]),
        ];
        for (width, edges) in widths {
            let right = |character| drawn(character, cell(width, 20))[0].right;
            let rights: Vec<u32> = "▏▎▍▌▋▊▉█".chars().map(right).collect();
            assert_eq!(rights, edges[1..], "width {width}");
            let left = |character| drawn(character, cell(width, 20))[0].left;
            assert_eq!(left('▐'), edges[4], "▐ at {width}");
            assert_eq!(left('▕'), edges[7], "▕ at {width}");
        }
    }

    // Each by itself, as `▚` and `▞`, or a table mirrored, tile the
    // cell all the same. Upper left, upper right, lower left, lower
    // right.
    #[test]
    fn a_quadrant_block_fills_the_quadrants_of_its_name() {
        let named = [
            ('▖', [0, 0, 1, 0]),
            ('▗', [0, 0, 0, 1]),
            ('▘', [1, 0, 0, 0]),
            ('▙', [1, 0, 1, 1]),
            ('▚', [1, 0, 0, 1]),
            ('▛', [1, 1, 1, 0]),
            ('▜', [1, 1, 0, 1]),
            ('▝', [0, 1, 0, 0]),
            ('▞', [0, 1, 1, 0]),
            ('▟', [0, 1, 1, 1]),
        ];
        let cell = cell(9, 17);
        for (character, [upper_left, upper_right, lower_left, lower_right]) in named {
            let row = |left, right| [vec![left; 4], vec![right; 5]].concat();
            let wanted = [
                vec![row(upper_left, upper_right); 8],
                vec![row(lower_left, lower_right); 9],
            ]
            .concat();
            let cover = coverage(&drawn(character, cell), cell);
            assert_eq!(cover, wanted, "{character}");
        }
    }

    // A block and the block that is its rest cover the cell once
    // between them, from two pixels on: `▀` and `▄`, `▌` and `▐`, the
    // four quadrants, each block of three quadrants and the one it
    // leaves. `▔` and `▇` do from eight pixels on.
    #[test]
    fn halves_quadrants_and_eighths_tile_the_cell() {
        let rests = ["█", "▀▄", "▌▐", "▕▉", "▘▝▖▗", "▙▝", "▛▗", "▜▖", "▟▘", "▚▞"];
        for cell in cells().filter(|cell| cell.width >= 2 && cell.height >= 2) {
            for characters in rests {
                tile(characters, cell);
            }
            if cell.height >= 8 {
                tile("▔▇", cell);
            }
        }
    }

    #[test]
    fn the_eighths_step_up_to_the_whole_from_the_foot_and_from_the_left() {
        for cell in cells() {
            let rising = "▁▂▃▄▅▆▇█".chars().map(|c| drawn(c, cell)[0]);
            let (tops, feet): (Vec<_>, Vec<_>) = rising.map(|part| (part.top, part.bottom)).unzip();
            assert!(tops.is_sorted_by(|a, b| a >= b), "{cell:?}: {tops:?}");
            assert!(feet.iter().all(|&foot| foot == cell.height), "{cell:?}");
            let rights: Vec<u32> = "▏▎▍▌▋▊▉█"
                .chars()
                .map(|c| drawn(c, cell)[0].right)
                .collect();
            assert!(rights.is_sorted(), "{cell:?}: {rights:?}");
            assert_eq!((tops[7], rights[7]), (0, cell.width), "{cell:?}");
        }
    }

    // A build that draws a shade as a full block fails here.
    #[test]
    fn a_shade_is_its_share_over_the_whole_cell_and_every_other_block_the_full_color() {
        for cell in cells() {
            for (character, share) in [('░', 0.25), ('▒', 0.5), ('▓', 0.75)] {
                let parts = drawn(character, cell);
                assert_eq!(parts.len(), 1, "{character}");
                let part = parts[0];
                let whole = [part.left, part.right, part.top, part.bottom];
                assert_eq!(
                    whole,
                    [0, cell.width, 0, cell.height],
                    "{character} in {cell:?}"
                );
                assert!((part.share - share).abs() < 1e-6, "{character}: {part:?}");
            }
            for character in ('\u{2580}'..='\u{259f}').filter(|c| !"░▒▓".contains(*c)) {
                let full = drawn(character, cell).iter().all(|part| part.share >= 1.0);
                assert!(full, "{character} in {cell:?}");
            }
        }
    }

    // The cut leaves the first eighth no pixel there. It keeps one,
    // so `▏` is as wide as `▎`; and `▇`, cut at the same place, is
    // the whole cell, over the row `▔` keeps. Text of 14 points with
    // lines half that apart is 7 pixels tall at a scale of 1.
    #[test]
    fn under_8_pixels_the_first_eighth_keeps_one_and_seven_eighths_are_the_whole() {
        for pixels in 1..8 {
            let narrow = cell(pixels, 17);
            for character in ['▏', '▎'] {
                let part = drawn(character, narrow)[0];
                assert_eq!([part.left, part.right], [0, 1], "{character} in {narrow:?}");
            }
            let flat = cell(8, pixels);
            let upper = drawn('▔', flat)[0];
            assert_eq!([upper.top, upper.bottom], [0, 1], "▔ in {flat:?}");
            assert_eq!(drawn('▇', flat), drawn('█', flat), "▇ in {flat:?}");
        }
    }
}
