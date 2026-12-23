use flux_color::Color;
use flux_drawlist::{Cell, CellGrid, CellRow, DrawList, Fill};
use flux_math::{PixelSize, Point, Scale};
use flux_renderer::Frame;

use crate::helpers::{
    BLACK, RED, RED_INK, SCALES, WHITE, area, capture_at, dark_pixels, full_row, grid, is_inked,
    whole_cell,
};

const HALF_BLACK: Color = Color::new(0.0, 0.0, 0.0, 0.5);

// Half a pixel past the 55th, at each of `SCALES`: 37 points at a
// scale of 1.5. Nothing is lost on the way to pixels and back, so
// the corner is the half itself and goes to pixel 56.
const BETWEEN_PIXELS: f32 = 55.5;
const NEAREST: u32 = 56;

fn between_pixels(scale: Scale) -> Point {
    Point::new(scale.points(BETWEEN_PIXELS), scale.points(BETWEEN_PIXELS))
}

// One row holding a letter at column 0 and one at column 80: the
// second is the first, moved 80 whole cells from the grid's first
// pixel. A build that moved the pen as the font does (8.43 pixels
// a letter in Menlo at a scale of 1, where the cell is 8) puts
// it 34 pixels on, and one that laid the two side by side puts
// it 79 cells back.
#[test]
fn column_80_of_a_grid_starts_80_whole_cells_from_the_grid_s_first_pixel() {
    for scale in SCALES {
        let Some((_, pixels)) = whole_cell(scale) else {
            return;
        };
        let cells = vec![Cell::new(0, 'M', BLACK), Cell::new(80, 'M', BLACK)];
        let mut list = DrawList::new();
        list.cell_grid(grid(
            Point::new(scale.points(3.0), 0.0),
            vec![CellRow { row: 0, cells }],
        ));
        let size = PixelSize {
            width: 3 + 82 * pixels.width,
            height: 2 * pixels.height,
        };
        let Some(frame) = capture_at(scale, size, &list) else {
            return;
        };
        let along = 3 + 80 * pixels.width;
        let first = area(&frame, 3..3 + 2 * pixels.width, 0..size.height);
        assert!(
            dark_pixels(&frame, 3..3 + 2 * pixels.width, 0..size.height) > 8,
            "no letter at column 0 at {scale:?}"
        );
        let moved = area(&frame, along..size.width, 0..size.height);
        assert_eq!(moved, first, "column 80 at {scale:?}, a cell {pixels:?}");
        assert!(
            !is_inked(&frame, 3 + 2 * pixels.width..along, 0..size.height),
            "ink between the two letters at {scale:?}"
        );
    }
}

// Eighty letters, each in its own cell: every column's pixels are
// the next column's, so no letter is a pixel nearer one neighbor
// than the other anywhere along the row. The first and the last
// column are left out, having a neighbor on one side only.
#[test]
fn every_column_of_a_full_row_is_drawn_the_same_a_whole_cell_apart() {
    for scale in SCALES {
        let Some((_, pixels)) = whole_cell(scale) else {
            return;
        };
        let mut list = DrawList::new();
        list.cell_grid(grid(between_pixels(scale), vec![full_row(0, 'M', 80)]));
        let size = PixelSize {
            width: NEAREST + 80 * pixels.width,
            height: NEAREST + pixels.height,
        };
        let Some(frame) = capture_at(scale, size, &list) else {
            return;
        };
        let column = |index: u32| {
            let left = NEAREST + index * pixels.width;
            area(&frame, left..left + pixels.width, 0..size.height)
        };
        let second = column(1);
        assert!(second.iter().any(|pixel| *pixel != Some(WHITE)));
        for index in 2..79 {
            assert_eq!(column(index), second, "column {index} at {scale:?}");
        }
    }
}

// A hundred rows from a corner half a pixel in, both ways: each
// row's pixels are the first row's, a whole cell below the row
// before. The view says which row and never where: a build that
// put each row on the nearest pixel to its own place in points
// (25 pixels are 16.67 points at a scale of 1.5) draws a third of
// these rows a pixel up, 24 pixels below one row and 26 above the
// next.
#[test]
fn a_hundred_rows_from_between_two_pixels_are_each_a_whole_cell_below_the_last() {
    for scale in SCALES {
        let Some((_, pixels)) = whole_cell(scale) else {
            return;
        };
        let mut list = DrawList::new();
        list.cell_grid(grid(
            between_pixels(scale),
            (0..100).map(|row| full_row(row, 'g', 4)).collect(),
        ));
        let size = PixelSize {
            width: NEAREST + 4 * pixels.width,
            height: NEAREST + 100 * pixels.height,
        };
        let Some(frame) = capture_at(scale, size, &list) else {
            return;
        };
        let row = |index: u32| {
            let top = NEAREST + index * pixels.height;
            area(&frame, 0..size.width, top..top + pixels.height)
        };
        let first = row(0);
        assert!(first.iter().any(|pixel| *pixel != Some(WHITE)));
        for index in 1..100 {
            assert!(
                row(index) == first,
                "row {index} at {scale:?}, a cell {pixels:?}"
            );
        }
    }
}

// A row is where its number says, and the rows a grid leaves out
// are left empty: rows 3 and 7 alone ink those two bands of the
// frame and no other.
#[test]
fn a_row_is_drawn_where_its_number_says_and_a_row_left_out_draws_nothing() {
    for scale in SCALES {
        let Some((_, pixels)) = whole_cell(scale) else {
            return;
        };
        let mut list = DrawList::new();
        list.cell_grid(grid(
            Point::new(0.0, 0.0),
            vec![full_row(7, 'M', 8), full_row(3, 'M', 8)],
        ));
        let size = PixelSize {
            width: 8 * pixels.width,
            height: 10 * pixels.height,
        };
        let Some(frame) = capture_at(scale, size, &list) else {
            return;
        };
        let band = |index: u32| {
            let top = index * pixels.height;
            area(&frame, 0..size.width, top..top + pixels.height)
        };
        for index in 0..10 {
            let inked = band(index).iter().any(|pixel| *pixel != Some(WHITE));
            assert_eq!(inked, index == 3 || index == 7, "row {index} at {scale:?}");
        }
        assert!(band(7) == band(3), "at {scale:?}");
    }
}

fn filled(origin: Point, fills: Vec<Fill>) -> CellGrid {
    CellGrid {
        fills,
        ..grid(origin, Vec::new())
    }
}

// Every pixel of the frame is `inside` within the cells from the
// grid's first pixel, as many across and down as said, and white
// everywhere else.
fn assert_fills_exactly(frame: &Frame, pixels: PixelSize, cells: (u32, u32), at: Scale) {
    let (right, bottom) = (
        NEAREST + cells.0 * pixels.width,
        NEAREST + cells.1 * pixels.height,
    );
    let inside = frame.pixel(NEAREST, NEAREST);
    assert_ne!(inside, Some(WHITE), "nothing at the first pixel at {at:?}");
    for y in 0..frame.height() {
        for x in 0..frame.width() {
            let within = (NEAREST..right).contains(&x) && (NEAREST..bottom).contains(&y);
            let expected = if within { inside } else { Some(WHITE) };
            assert_eq!(frame.pixel(x, y), expected, "at {x}, {y} at {at:?}");
        }
    }
}

// A terminal's worth of one-cell fills, half clear, from a corner
// half a pixel in: a gap between two would be white and a pixel
// two of them shared darker, and every pixel is the one gray, up
// to exactly 80 cells along and 24 down. The same cells as rects
// of the view's, each placed in points, leave a gap at 1 in 80 of
// their seams at a scale of 1.5: a cell's edge worked out twice, as
// one rect's right and the next one's left, goes to two pixels.
#[test]
fn one_cell_fills_side_by_side_and_row_on_row_meet_with_no_gap_and_none_doubled() {
    for scale in SCALES {
        let Some((_, pixels)) = whole_cell(scale) else {
            return;
        };
        let fills = (0_u16..24)
            .flat_map(|row| (0_u16..80).map(move |column| (row, column)))
            .map(|(row, column)| Fill::new(row, column..column + 1, HALF_BLACK))
            .collect();
        let mut list = DrawList::new();
        list.cell_grid(filled(between_pixels(scale), fills));
        let size = PixelSize {
            width: NEAREST + 82 * pixels.width,
            height: NEAREST + 26 * pixels.height,
        };
        let Some(frame) = capture_at(scale, size, &list) else {
            return;
        };
        assert_fills_exactly(&frame, pixels, (80, 24), scale);
    }
}

// The same down one column for a hundred rows, where a row put on
// its own nearest pixel would leave a white line or a darker one
// between two fills.
#[test]
fn one_cell_fills_down_a_hundred_rows_meet_with_no_gap_and_none_doubled() {
    for scale in SCALES {
        let Some((_, pixels)) = whole_cell(scale) else {
            return;
        };
        let fills = (0_u16..100)
            .map(|row| Fill::new(row, 0..1, HALF_BLACK))
            .collect();
        let mut list = DrawList::new();
        list.cell_grid(filled(between_pixels(scale), fills));
        let size = PixelSize {
            width: NEAREST + 2 * pixels.width,
            height: NEAREST + 101 * pixels.height,
        };
        let Some(frame) = capture_at(scale, size, &list) else {
            return;
        };
        assert_fills_exactly(&frame, pixels, (1, 100), scale);
    }
}

// A fill of many columns is its cells and no more, the same pixels
// as a fill a cell.
#[test]
fn a_fill_of_ten_columns_covers_those_ten_cells_exactly() {
    for scale in SCALES {
        let Some((_, pixels)) = whole_cell(scale) else {
            return;
        };
        let origin = between_pixels(scale);
        let size = PixelSize {
            width: NEAREST + 14 * pixels.width,
            height: NEAREST + 4 * pixels.height,
        };
        let drawn = |fills: Vec<Fill>| {
            let mut list = DrawList::new();
            list.cell_grid(filled(origin, fills));
            capture_at(scale, size, &list)
        };
        let each = (2_u16..12)
            .map(|column| Fill::new(1, column..column + 1, RED_INK))
            .collect();
        let (Some(one), Some(ten)) = (drawn(vec![Fill::new(1, 2..12, RED_INK)]), drawn(each))
        else {
            return;
        };
        assert!(one == ten, "at {scale:?}");
        let (left, top) = (NEAREST + 2 * pixels.width, NEAREST + pixels.height);
        let (right, bottom) = (left + 10 * pixels.width, top + pixels.height);
        for (x, y) in [(left, top), (right - 1, bottom - 1)] {
            assert_eq!(one.pixel(x, y), Some(RED), "inside, at {x}, {y}");
        }
        for (x, y) in [
            (left - 1, top),
            (left, top - 1),
            (right, top),
            (left, bottom),
        ] {
            assert_eq!(one.pixel(x, y), Some(WHITE), "outside, at {x}, {y}");
        }
    }
}

// A fill is behind the grid's characters wherever it is in the
// list of fills and whichever row it is on: the letter is drawn
// over it, and the fill shows round the letter.
#[test]
fn a_fill_is_drawn_under_its_grid_s_characters() {
    for scale in SCALES {
        let Some((_, pixels)) = whole_cell(scale) else {
            return;
        };
        let mut list = DrawList::new();
        list.cell_grid(CellGrid {
            fills: vec![Fill::new(0, 0..2, RED_INK)],
            ..grid(Point::new(0.0, 0.0), vec![full_row(0, 'M', 1)])
        });
        let size = PixelSize {
            width: 2 * pixels.width,
            height: pixels.height,
        };
        let Some(frame) = capture_at(scale, size, &list) else {
            return;
        };
        let letter = dark_pixels(&frame, 0..pixels.width, 0..size.height);
        assert!(
            letter > 8,
            "{letter} dark pixels of the letter at {scale:?}"
        );
        assert_eq!(frame.pixel(0, 0), Some(RED), "the fill round the letter");
        let beside = area(&frame, pixels.width..size.width, 0..size.height);
        assert!(
            beside.iter().all(|pixel| *pixel == Some(RED)),
            "the cell beside is all fill at {scale:?}"
        );
    }
}

// The grid's corner goes to a whole pixel once and every cell
// steps from it: a grid a hair under half a pixel on is drawn as
// the grid on the pixel before, and one half a pixel on as the
// grid on the pixel after. A build that put each column on its own
// nearest pixel draws most of the first grid's columns a pixel on:
// far along the row a hair is less than an f32 keeps.
#[test]
fn a_grid_between_two_pixels_is_drawn_as_the_grid_on_the_nearest_whole_one() {
    for scale in SCALES {
        let Some((_, pixels)) = whole_cell(scale) else {
            return;
        };
        let size = PixelSize {
            width: 82 * pixels.width,
            height: 3 * pixels.height,
        };
        let drawn_at = |pixels_in: f32| {
            let corner = scale.points(pixels_in);
            let mut list = DrawList::new();
            list.cell_grid(CellGrid {
                fills: vec![Fill::new(1, 0..80, HALF_BLACK)],
                ..grid(
                    Point::new(corner, corner),
                    vec![full_row(0, 'M', 80), full_row(1, 'g', 80)],
                )
            });
            capture_at(scale, size, &list)
        };
        let (Some(before), Some(under_half), Some(half), Some(after)) = (
            drawn_at(3.0),
            drawn_at(3.499_99),
            drawn_at(3.5),
            drawn_at(4.0),
        ) else {
            return;
        };
        assert!(is_inked(&before, 0..size.width, 0..size.height));
        assert!(before != after, "a pixel on is another picture");
        assert!(under_half == before, "under half a pixel on at {scale:?}");
        assert!(half == after, "half a pixel on at {scale:?}");
    }
}
