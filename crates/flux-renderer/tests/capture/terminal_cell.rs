use flux_drawlist::{DrawList, Text};
use flux_font::{CellSize, TerminalFace};
use flux_math::{PixelSize, Point, Scale};

use crate::helpers::{
    BLACK, MENLO, MENLO_FONT, capture_at, capture_in, cell_at, cell_in, dark_pixels, is_dark,
};

// A build whose cell was the font's own advance (8.43 pixels at
// scale 1 in Menlo) fails here.
#[test]
fn the_terminal_s_cell_is_whole_pixels_at_scales_1_1_5_and_2() {
    for (scale, height) in [(1.0, 17), (1.5, 25), (2.0, 34)] {
        let Some((cell, pixels)) = cell_at(Scale(scale)) else {
            return;
        };
        let pixels = pixels.unwrap_or_else(|| panic!("{cell:?} at {scale} is part pixels"));
        assert!(pixels.width >= 1, "{cell:?} at {scale}");
        assert_eq!(
            pixels.height, height,
            "14 points, lines 1.2 apart, at {scale}"
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn menlo_at_14_points_is_8_13_and_17_pixels_wide_at_scales_1_1_5_and_2() {
    for (scale, width) in [(1.0, 8), (1.5, 13), (2.0, 17)] {
        let Some((cell, pixels)) = cell_at(Scale(scale)) else {
            return;
        };
        assert_eq!(pixels.map(|pixels| pixels.width), Some(width), "{cell:?}");
    }
}

fn letter_at(column: u16, cell: CellSize) -> Text {
    Text {
        content: "M".to_owned(),
        origin: Point::new(f32::from(column) * cell.width, 0.0),
        font: MENLO_FONT,
        color: BLACK,
    }
}

// A letter at column 0 and one at column 80, each placed by the
// cell: the second is the first, moved 80 whole cells and not a
// pixel more or less. A cell that was the font's own advance is
// part pixels and fails at once; a letter put a pixel off, as by
// rounding 1039.99 down at a scale of 1.5, fails the comparison.
#[test]
fn column_80_of_a_line_in_the_terminal_s_font_starts_80_whole_cells_along() {
    for scale in [1.0, 1.5, 2.0].map(Scale) {
        let Some((cell, pixels)) = cell_at(scale) else {
            return;
        };
        let pixels = pixels.unwrap_or_else(|| panic!("{cell:?} is part pixels"));
        let mut list = DrawList::new();
        list.text(letter_at(0, cell));
        list.text(letter_at(80, cell));
        let size = PixelSize {
            width: 82 * pixels.width,
            height: 2 * pixels.height,
        };
        let Some(frame) = capture_at(scale, size, &list) else {
            return;
        };
        let along = 80 * pixels.width;
        let first: Vec<(u32, u32)> = (0..size.height)
            .flat_map(|y| (0..2 * pixels.width).map(move |x| (x, y)))
            .filter(|&(x, y)| is_dark(&frame, x, y))
            .collect();
        assert!(first.len() > 8, "no letter at column 0 at {scale:?}");
        let moved: Vec<(u32, u32)> = (0..size.height)
            .flat_map(|y| (along..size.width).map(move |x| (x - along, y)))
            .filter(|&(x, y)| is_dark(&frame, x + along, y))
            .collect();
        assert_eq!(moved, first, "column 80 at {scale:?}, a cell {pixels:?}");
        let between = dark_pixels(&frame, 2 * pixels.width..along, 0..size.height);
        assert_eq!(between, 0, "ink between the two letters at {scale:?}");
    }
}

// How many more clear rows a full block has above it than below
// it in its cell, with the terminal's lines `line_spacing` times
// the text's size apart. Its ink is inside the cell's rows.
fn block_s_lean(line_spacing: f32, scale: Scale) -> Option<i64> {
    let terminal = TerminalFace {
        line_spacing,
        ..MENLO
    };
    let (cell, pixels) = cell_in(terminal, scale)?;
    let pixels = pixels.unwrap_or_else(|| panic!("{cell:?} is part pixels"));
    let mut list = DrawList::new();
    list.text(Text {
        content: "█".to_owned(),
        origin: Point::new(0.0, cell.height),
        font: MENLO_FONT,
        color: BLACK,
    });
    let size = PixelSize {
        width: 4 * pixels.width,
        height: 3 * pixels.height,
    };
    let frame = capture_in(terminal, scale, size, &list)?;
    let inked: Vec<u32> = (0..size.height)
        .filter(|&y| dark_pixels(&frame, 0..size.width, y..y + 1) > 0)
        .collect();
    let (Some(&top), Some(&bottom)) = (inked.first(), inked.last()) else {
        panic!("no block drawn with lines {line_spacing} apart at {scale:?}");
    };
    let above = i64::from(top) - i64::from(pixels.height);
    let below = i64::from(2 * pixels.height - 1) - i64::from(bottom);
    assert!(
        above >= 0 && below >= 0,
        "with lines {line_spacing} apart at {scale:?} a block leaves its cell: {above} rows \
         clear above it and {below} below"
    );
    Some(above - below)
}

// Text in the terminal's face is drawn in a line as tall as the
// cell, so a glyph is as far off its cell's middle as its font
// puts it, wherever the settings put the lines. (Menlo's full
// block leans three rows down on Retina.) In a line box of its
// own, 1.3 times its size whatever the settings say, it leaned
// 17 rows the other way with the lines twice the size apart.
#[test]
fn a_glyph_in_the_terminal_s_face_sits_the_same_in_a_tight_cell_and_a_tall_one() {
    for scale in [1.0, 2.0].map(Scale) {
        let (Some(tight), Some(tall)) = (block_s_lean(1.2, scale), block_s_lean(2.0, scale)) else {
            return;
        };
        assert!(
            (tight - tall).abs() <= 2,
            "at {scale:?} a block leans {tight} rows with lines 1.2 apart and {tall} with \
             lines 2 apart"
        );
    }
}
