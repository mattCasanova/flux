use flux_color::Color;
use flux_drawlist::{CellGrid, DrawList, Fill};
use flux_font::{CellPixels as _, Measure as _};
use flux_math::{PixelSize, Point, Scale};
use flux_renderer::Renderer;

use crate::helpers::{MENLO, MENLO_SIZE, RED, RED_INK, SCALES, WHITE, grid, whole};

const ANY_SIZE: PixelSize = PixelSize {
    width: 16,
    height: 16,
};

fn renderer(size: PixelSize, scale: Scale) -> Option<Renderer> {
    flux_testgpu::or_skip(Renderer::headless(size, scale, MENLO))
}

// What a shell's PTY is told a cell is. It is the cell the views lay
// out by, turned back into pixels, and those come out whole: a build
// that gave the font's own advance, or the points themselves, or
// the two sides the wrong way round, fails here.
#[test]
fn the_cell_in_pixels_is_the_cell_in_points_times_the_scale_at_scales_1_1_5_and_2() {
    for (scale, height) in [(1.0, 17), (1.5, 25), (2.0, 34)] {
        let scale = Scale(scale);
        let Some(renderer) = renderer(ANY_SIZE, scale) else {
            return;
        };
        let cell = renderer.cell(MENLO_SIZE);
        let pixels = renderer.cell_pixels(MENLO_SIZE);
        assert_eq!(
            whole(scale.pixels(cell.width)),
            Some(pixels.width),
            "{cell:?} and {pixels:?} at {scale:?}"
        );
        assert_eq!(
            whole(scale.pixels(cell.height)),
            Some(pixels.height),
            "{cell:?} and {pixels:?} at {scale:?}"
        );
        assert!(pixels.width >= 1, "{pixels:?} at {scale:?}");
        assert_eq!(
            pixels.height, height,
            "14 points, lines 1.2 apart, at {scale:?}"
        );
        assert!(
            pixels.width < pixels.height,
            "a letter is narrower than its line: {pixels:?} at {scale:?}"
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn menlo_s_cell_at_14_points_is_8_by_17_13_by_25_and_17_by_34_pixels() {
    for (scale, width, height) in [(1.0, 8, 17), (1.5, 13, 25), (2.0, 17, 34)] {
        let Some(renderer) = renderer(ANY_SIZE, Scale(scale)) else {
            return;
        };
        assert_eq!(
            renderer.cell_pixels(MENLO_SIZE),
            PixelSize { width, height },
            "at {scale}"
        );
    }
}

// A window dragged from a Retina screen to a plain one: the renderer
// told the new scale says the new screen's cell, the one a renderer
// made on that screen says.
#[test]
fn a_renderer_told_a_new_scale_says_the_cell_in_pixels_of_that_scale() {
    let Some(mut moved) = renderer(ANY_SIZE, Scale(2.0)) else {
        return;
    };
    let on_retina = moved.cell_pixels(MENLO_SIZE);
    for scale in [Scale(1.0), Scale(1.5), Scale(2.0)] {
        let Some(made_there) = renderer(ANY_SIZE, scale) else {
            return;
        };
        moved.set_scale(scale);
        assert_eq!(
            moved.cell_pixels(MENLO_SIZE),
            made_there.cell_pixels(MENLO_SIZE),
            "at {scale:?}"
        );
    }
    assert_eq!(moved.cell_pixels(MENLO_SIZE), on_retina, "and back");
    moved.set_scale(Scale(1.0));
    assert_ne!(moved.cell_pixels(MENLO_SIZE), on_retina, "a plain screen's");
}

// The number told is the number drawn with. One cell of a grid is
// filled, column 7 of row 5, and the frame is read back: the fill
// covers exactly the pixels that cell has if a cell is as many
// pixels each way as the renderer says, and no pixel else. A cell
// said a pixel wider or shorter than it is drawn puts the fill's
// edge 7 or 5 pixels off.
#[test]
fn a_grid_s_cell_is_drawn_exactly_as_many_pixels_each_way_as_the_cell_in_pixels_says() {
    const COLUMN: u16 = 7;
    const ROW: u16 = 5;
    for scale in SCALES {
        let Some(sized) = renderer(ANY_SIZE, scale) else {
            return;
        };
        let pixels = sized.cell_pixels(MENLO_SIZE);
        let size = PixelSize {
            width: (u32::from(COLUMN) + 2) * pixels.width,
            height: (u32::from(ROW) + 2) * pixels.height,
        };
        let Some(mut renderer) = renderer(size, scale) else {
            return;
        };
        assert_eq!(renderer.cell_pixels(MENLO_SIZE), pixels, "at {scale:?}");
        let mut list = DrawList::new();
        list.cell_grid(CellGrid {
            fills: vec![Fill::new(ROW, COLUMN..COLUMN + 1, RED_INK)],
            ..grid(Point::new(0.0, 0.0), Vec::new())
        });
        let frame = renderer.capture(Color::WHITE, &list).expect("a capture");
        let across = u32::from(COLUMN) * pixels.width..(u32::from(COLUMN) + 1) * pixels.width;
        let down = u32::from(ROW) * pixels.height..(u32::from(ROW) + 1) * pixels.height;
        for y in 0..size.height {
            for x in 0..size.width {
                let expected = if across.contains(&x) && down.contains(&y) {
                    RED
                } else {
                    WHITE
                };
                assert_eq!(
                    frame.pixel(x, y),
                    Some(expected),
                    "at {x}, {y} at {scale:?}, a cell said to be {pixels:?}"
                );
            }
        }
    }
}
