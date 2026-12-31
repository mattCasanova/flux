use flux_color::Color;
use flux_drawlist::{Cell, CellGrid, CellRow, DrawList, Fill, FillKind, LineStyle};
use flux_math::num::{f32_from_u32, usize_from_u32, whole_pixels};
use flux_math::{PixelSize, Point, Rect, Scale};
use flux_renderer::Frame;

use crate::helpers::{
    BLACK, BLUE, BLUE_INK, MENLO_SIZE, RED, RED_INK, SCALES, WHITE, capture_at, whole_cell,
};

const HALF_BLACK: Color = Color::new(0.0, 0.0, 0.0, 0.5);

// Half a pixel past the 55th, at each of `SCALES`: the grid's corner
// goes to pixel 56.
const BETWEEN_PIXELS: f32 = 55.5;
const NEAREST: u32 = 56;

// The cell the fill is on: column 2 of row 1.
const COLUMN: u16 = 2;
const ROW: u16 = 1;

// One cell's pixels, as its edges.
#[derive(Clone, Copy, Debug)]
struct CellPixels {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

impl CellPixels {
    const fn holds(self, x: u32, y: u32) -> bool {
        self.left <= x && x < self.right && self.top <= y && y < self.bottom
    }
}

fn cell_pixels(pixels: PixelSize) -> CellPixels {
    let left = NEAREST + u32::from(COLUMN) * pixels.width;
    let top = NEAREST + u32::from(ROW) * pixels.height;
    CellPixels {
        left,
        top,
        right: left + pixels.width,
        bottom: top + pixels.height,
    }
}

fn frame_size(pixels: PixelSize) -> PixelSize {
    PixelSize {
        width: NEAREST + 5 * pixels.width,
        height: NEAREST + 3 * pixels.height,
    }
}

fn grid_of(scale: Scale, fills: Vec<Fill>, rows: Vec<CellRow>) -> CellGrid {
    CellGrid {
        origin: Point::new(scale.points(BETWEEN_PIXELS), scale.points(BETWEEN_PIXELS)),
        size: MENLO_SIZE,
        rows,
        fills,
    }
}

// The frame of one fill of `kind` on the cell, in `color`, with the
// cell's pixels.
fn drawn(scale: Scale, kind: FillKind, color: Color) -> Option<(Frame, CellPixels)> {
    let (_, pixels) = whole_cell(scale)?;
    let fill = Fill::new(ROW, COLUMN..COLUMN + 1, color).of_kind(kind);
    let mut list = DrawList::new();
    list.cell_grid(grid_of(scale, vec![fill], Vec::new()));
    let frame = capture_at(scale, frame_size(pixels), &list)?;
    Some((frame, cell_pixels(pixels)))
}

// Every pixel `colored` says is the fill's is `ink`, whole, and
// every other pixel of the frame is white: no pixel is part colored,
// so every edge of the fill is on a pixel's edge.
fn assert_colors_exactly(
    frame: &Frame,
    ink: [u8; 4],
    colored: impl Fn(u32, u32) -> bool,
    what: &str,
) {
    for y in 0..frame.height() {
        for x in 0..frame.width() {
            let wanted = if colored(x, y) { ink } else { WHITE };
            assert_eq!(frame.pixel(x, y), Some(wanted), "{what}: pixel {x}, {y}");
        }
    }
}

// How thick each line is asked for, in points: a cursor's line as a
// view asks for it at this size of font, and a hairline.
const LINE: f32 = 2.0;
const HAIRLINE: f32 = 1.0;
const FOOT: FillKind = FillKind::Foot { thickness: LINE };
const LEFT_EDGE: FillKind = FillKind::LeftEdge { thickness: LINE };
const BORDER: FillKind = FillKind::Border {
    thickness: HAIRLINE,
};

// Points to the nearest pixel, and one at least: 2 points are 2, 3
// and 4 pixels at scales 1, 1.5 and 2, and 1 point is 1, 2 and 2.
fn pixels_thick(thickness: f32, scale: Scale) -> u32 {
    whole_pixels(scale.pixels(thickness).round()).max(1)
}

#[test]
fn a_whole_fill_is_every_pixel_of_its_cell_and_no_pixel_more() {
    for scale in SCALES {
        let Some((frame, cell)) = drawn(scale, FillKind::Whole, RED_INK) else {
            return;
        };
        assert_colors_exactly(&frame, RED, |x, y| cell.holds(x, y), &format!("{scale:?}"));
    }
}

#[test]
fn a_foot_is_whole_pixels_thick_along_the_last_rows_of_its_cell() {
    for scale in SCALES {
        let Some((frame, cell)) = drawn(scale, FOOT, RED_INK) else {
            return;
        };
        let thick = pixels_thick(LINE, scale);
        assert!(
            (2..cell.bottom - cell.top).contains(&thick),
            "{thick} at {scale:?}"
        );
        assert_colors_exactly(
            &frame,
            RED,
            |x, y| cell.holds(x, y) && y >= cell.bottom - thick,
            &format!("{scale:?}, {thick} thick"),
        );
    }
}

#[test]
fn a_left_edge_is_whole_pixels_thick_down_the_first_columns_of_its_cell() {
    for scale in SCALES {
        let Some((frame, cell)) = drawn(scale, LEFT_EDGE, RED_INK) else {
            return;
        };
        let thick = pixels_thick(LINE, scale);
        assert!(
            (2..cell.right - cell.left).contains(&thick),
            "{thick} at {scale:?}"
        );
        assert_colors_exactly(
            &frame,
            RED,
            |x, y| cell.holds(x, y) && x < cell.left + thick,
            &format!("{scale:?}, {thick} thick"),
        );
    }
}

// How thick a line is, is its view's to say and not the renderer's:
// a line asked for twice as thick is drawn twice as thick, one
// asked for at a fraction of a pixel is one whole pixel, and one
// asked for thicker than its cell is the cell and no pixel more.
#[test]
fn a_line_is_as_thick_as_it_was_asked_for_one_pixel_at_least_and_its_cell_at_most() {
    for scale in SCALES {
        for thickness in [0.1, 1.0, 4.0, 1000.0] {
            let foot = FillKind::Foot { thickness };
            let Some((frame, cell)) = drawn(scale, foot, RED_INK) else {
                return;
            };
            let thick = pixels_thick(thickness, scale).min(cell.bottom - cell.top);
            assert_colors_exactly(
                &frame,
                RED,
                |x, y| cell.holds(x, y) && y >= cell.bottom - thick,
                &format!("{thickness} points at {scale:?}, {thick} thick"),
            );
        }
    }
}

fn on_the_border(cell: CellPixels, thick: u32, x: u32, y: u32) -> bool {
    cell.holds(x, y)
        && (x < cell.left + thick
            || x >= cell.right - thick
            || y < cell.top + thick
            || y >= cell.bottom - thick)
}

#[test]
fn a_border_is_four_sides_inside_its_cell_with_the_middle_left_clear() {
    for scale in SCALES {
        let Some((frame, cell)) = drawn(scale, BORDER, RED_INK) else {
            return;
        };
        let thick = pixels_thick(HAIRLINE, scale);
        assert!(
            2 * thick < cell.right - cell.left,
            "a middle to leave clear at {scale:?}"
        );
        assert_colors_exactly(
            &frame,
            RED,
            |x, y| on_the_border(cell, thick, x, y),
            &format!("{scale:?}, {thick} thick"),
        );
    }
}

// Half clear, a pixel two sides both colored would be darker than
// the rest: every pixel of the border is the one gray, its corners
// too.
#[test]
fn a_border_s_sides_share_no_pixel_at_its_corners() {
    for scale in SCALES {
        let Some((frame, cell)) = drawn(scale, BORDER, HALF_BLACK) else {
            return;
        };
        let corner = frame.pixel(cell.left, cell.top).expect("a corner");
        let side = frame
            .pixel(cell.left, u32::midpoint(cell.top, cell.bottom))
            .expect("a side");
        assert_eq!(corner, side, "{scale:?}");
        assert_ne!(corner, WHITE);
        assert_colors_exactly(
            &frame,
            side,
            |x, y| on_the_border(cell, pixels_thick(HAIRLINE, scale), x, y),
            &format!("{scale:?}"),
        );
    }
}

// A cursor is added after what is behind its row, and is over it:
// its cell is the cursor's color alone, and the rest of the row
// the row's.
#[test]
fn a_fill_added_after_another_is_drawn_over_it() {
    for scale in SCALES {
        let Some((_, pixels)) = whole_cell(scale) else {
            return;
        };
        let fills = vec![
            Fill::new(ROW, 0..5, BLUE_INK),
            Fill::new(ROW, COLUMN..COLUMN + 1, RED_INK),
        ];
        let mut list = DrawList::new();
        list.cell_grid(grid_of(scale, fills, Vec::new()));
        let Some(frame) = capture_at(scale, frame_size(pixels), &list) else {
            return;
        };
        let cell = cell_pixels(pixels);
        for y in cell.top..cell.bottom {
            for x in NEAREST..frame.width() {
                let wanted = if cell.holds(x, y) { RED } else { BLUE };
                assert_eq!(frame.pixel(x, y), Some(wanted), "{scale:?}: {x}, {y}");
            }
        }
    }
}

// The frame of one character on the cell, with `fills`.
fn character_with(
    scale: Scale,
    (character, ink): (char, Color),
    fills: Vec<Fill>,
) -> Option<(Frame, CellPixels)> {
    let (_, pixels) = whole_cell(scale)?;
    let row = CellRow {
        row: ROW,
        cells: vec![Cell::new(COLUMN, character, ink)],
    };
    let mut list = DrawList::new();
    list.cell_grid(grid_of(scale, fills, vec![row]));
    let frame = capture_at(scale, frame_size(pixels), &list)?;
    Some((frame, cell_pixels(pixels)))
}

fn on_the_cell(kind: FillKind, color: Color) -> Fill {
    Fill::new(ROW, COLUMN..COLUMN + 1, color).of_kind(kind)
}

// Whether a fill of `kind`, one of the four above, colors the pixel.
fn colors(kind: FillKind, scale: Scale, cell: CellPixels, x: u32, y: u32) -> bool {
    let line = pixels_thick(LINE, scale);
    cell.holds(x, y)
        && match kind {
            FillKind::Whole => true,
            FillKind::Foot { .. } => y >= cell.bottom - line,
            FillKind::LeftEdge { .. } => x < cell.left + line,
            FillKind::Border { .. } => on_the_border(cell, pixels_thick(HAIRLINE, scale), x, y),
            FillKind::UnderText { .. } | FillKind::ThroughText { .. } => {
                panic!("a line of the text is where the font puts it: ask the frame")
            }
        }
}

// The rows of the frame with a red pixel in them, and the rows with
// any ink in the frame of the letter alone, each as its first and
// its last.
fn rows_where(frame: &Frame, wanted: impl Fn([u8; 4]) -> bool) -> Option<(u32, u32)> {
    let rows: Vec<u32> = (0..frame.height())
        .filter(|y| (0..frame.width()).any(|x| frame.pixel(x, *y).is_some_and(&wanted)))
        .collect();
    Some((*rows.first()?, *rows.last()?))
}

// A line of the text over a letter: the line's first and last rows
// of pixels, and the letter's.
#[derive(Clone, Copy, Debug)]
struct Lined {
    line: (u32, u32),
    letter: (u32, u32),
}

// A black `x` alone, and with a red line of `kind` over it. None
// where there is no GPU to draw on.
fn an_x_with_a_line(scale: Scale, kind: FillKind) -> Option<(Frame, Frame, CellPixels)> {
    let line = on_the_cell(kind, RED_INK).over_text();
    let (alone, cell) = character_with(scale, ('x', BLACK), Vec::new())?;
    let (lined, _) = character_with(scale, ('x', BLACK), vec![line])?;
    Some((alone, lined, cell))
}

// The line is whole rows of red from side to side of its cell, and
// every other pixel is as the letter alone left it.
fn read(alone: &Frame, lined: &Frame, cell: CellPixels) -> Lined {
    let line = rows_where(lined, |pixel| pixel == RED).expect("the line is drawn");
    for y in 0..lined.height() {
        for x in 0..lined.width() {
            if cell.holds(x, y) && (line.0..=line.1).contains(&y) {
                assert_eq!(lined.pixel(x, y), Some(RED), "{x}, {y}");
            } else {
                assert_eq!(lined.pixel(x, y), alone.pixel(x, y), "{x}, {y}");
            }
        }
    }
    let letter = rows_where(alone, |pixel| pixel != WHITE).expect("the letter is drawn");
    Lined { line, letter }
}

// Whole rows of pixels from side to side of its cell, as thick as
// asked, inside the cell and clear of the letter's feet: a line
// under a word is not the foot of its letters.
#[test]
fn a_line_under_the_text_is_below_a_letter_s_feet_and_inside_its_cell() {
    for scale in SCALES {
        let under = FillKind::UnderText {
            thickness: HAIRLINE,
            style: LineStyle::Solid,
        };
        let Some((alone, lined, cell)) = an_x_with_a_line(scale, under) else {
            return;
        };
        let Lined {
            line: (top, last),
            letter: (_, feet),
        } = read(&alone, &lined, cell);
        assert_eq!(last - top + 1, pixels_thick(HAIRLINE, scale), "{scale:?}");
        assert!(
            top > feet,
            "{scale:?}: the line at {top}, the feet at {feet}"
        );
        assert!(last < cell.bottom, "{scale:?}: {last} in {cell:?}");
    }
}

// The rows and the columns of the frame with a red pixel in them.
fn red_rows_and_columns(frame: &Frame) -> (Vec<u32>, Vec<u32>) {
    let is_red = |x: u32, y: u32| frame.pixel(x, y) == Some(RED);
    let rows = (0..frame.height())
        .filter(|y| (0..frame.width()).any(|x| is_red(x, *y)))
        .collect();
    let columns = (0..frame.width())
        .filter(|x| (0..frame.height()).any(|y| is_red(*x, y)))
        .collect();
    (rows, columns)
}

// Each kind of line under the text on one cell, as pixels: a double
// one is two bands of rows with as many clear rows between them, a
// dotted one squares on every other step of its thickness from the
// grid's left edge, and a dashed one the first half of the cell.
#[test]
fn a_double_a_dotted_and_a_dashed_line_are_each_their_own_pixels() {
    for scale in SCALES {
        let thick = pixels_thick(HAIRLINE, scale);
        let of = |style| {
            let kind = FillKind::UnderText {
                thickness: HAIRLINE,
                style,
            };
            drawn(scale, kind, RED_INK).map(|(frame, cell)| (red_rows_and_columns(&frame), cell))
        };
        let (Some(((solid, across), cell)), Some(((double, _), _))) =
            (of(LineStyle::Solid), of(LineStyle::Double))
        else {
            return;
        };
        let whole: Vec<u32> = (cell.left..cell.right).collect();
        assert_eq!(across, whole, "{scale:?}: a whole line, from side to side");
        assert_eq!(
            double.len(),
            usize_from_u32(thick * 2),
            "{scale:?}: {double:?}"
        );
        let (first, last) = (double[0], double[double.len() - 1]);
        assert_eq!(last - first + 1, thick * 3, "{scale:?}: {double:?}");
        assert!(last < cell.bottom, "{scale:?}: {double:?} in {cell:?}");

        let Some(((rows, dots), _)) = of(LineStyle::Dotted) else {
            return;
        };
        assert_eq!(
            rows.len(),
            solid.len(),
            "{scale:?}: as thick as a whole line"
        );
        let wanted: Vec<u32> = whole
            .iter()
            .copied()
            .filter(|x| ((x - NEAREST) / thick).is_multiple_of(2))
            .collect();
        assert_eq!(dots, wanted, "{scale:?}");

        let Some(((_, dashes), _)) = of(LineStyle::Dashed) else {
            return;
        };
        let half = (cell.right - cell.left).div_ceil(2);
        let first_half: Vec<u32> = (cell.left..cell.left + half).collect();
        assert_eq!(dashes, first_half, "{scale:?}");
    }
}

// The first and the last row with any ink in a column of pixels.
fn inked_rows(frame: &Frame, x: u32) -> Option<(u32, u32)> {
    let inked = |y: &u32| frame.pixel(x, *y).is_some_and(|pixel| pixel != WHITE);
    let first = (0..frame.height()).find(inked)?;
    let last = (0..frame.height()).rev().find(inked)?;
    Some((first, last))
}

// A wavy line under two cells: the frame, the first cell and how
// many pixels wide a cell is. None where there is no GPU to draw on.
fn a_wave_under_two_cells(scale: Scale) -> Option<(Frame, CellPixels, u32)> {
    let (_, pixels) = whole_cell(scale)?;
    let curly = FillKind::UnderText {
        thickness: HAIRLINE,
        style: LineStyle::Curly,
    };
    let fill = Fill::new(ROW, COLUMN..COLUMN + 2, RED_INK).of_kind(curly);
    let mut list = DrawList::new();
    list.cell_grid(grid_of(scale, vec![fill], Vec::new()));
    let frame = capture_at(scale, frame_size(pixels), &list)?;
    Some((frame, cell_pixels(pixels), pixels.width))
}

// Ink in every column from side to side of its cells and in no
// other, three thicknesses of rows and inside its cells, and each
// column's ink touching the next one's, so the line is not broken.
#[test]
fn a_wavy_line_is_unbroken_from_side_to_side_and_inside_its_cells() {
    for scale in SCALES {
        let Some((frame, cell, wide)) = a_wave_under_two_cells(scale) else {
            return;
        };
        let (left, right) = (cell.left, cell.left + 2 * wide);
        let of = |x: u32| inked_rows(&frame, x);
        for x in 0..frame.width() {
            let under_the_cells = (left..right).contains(&x);
            assert_eq!(of(x).is_some(), under_the_cells, "{scale:?}: column {x}");
        }
        let tall = pixels_thick(HAIRLINE, scale) * 3;
        let highest = (left..right).filter_map(of).map(|(top, _)| top).min();
        let lowest = (left..right).filter_map(of).map(|(_, foot)| foot).max();
        let (Some(highest), Some(lowest)) = (highest, lowest) else {
            panic!("{scale:?}: no wave was drawn");
        };
        assert_eq!(lowest - highest + 1, tall, "{scale:?}: {highest}, {lowest}");
        assert!(
            cell.top < highest && lowest < cell.bottom,
            "{scale:?}: {cell:?}"
        );
        for x in left..right - 1 {
            let (Some((top, foot)), Some((next_top, next_foot))) = (of(x), of(x + 1)) else {
                panic!("{scale:?}: no ink at column {x}");
            };
            assert!(
                top <= next_foot + 1 && next_top <= foot + 1,
                "{scale:?}: the line breaks after column {x}"
            );
        }
    }
}

// Up a quarter of the way into a cell and down three quarters in,
// and the second cell's wave the first's again, pixel for pixel: one
// cell's wave goes on into the next.
#[test]
fn a_wavy_line_goes_up_and_down_once_a_cell_and_each_cell_s_wave_is_the_same() {
    for scale in SCALES {
        let Some((frame, cell, wide)) = a_wave_under_two_cells(scale) else {
            return;
        };
        let left = cell.left;
        let up = inked_rows(&frame, left + wide / 4);
        let down = inked_rows(&frame, left + 3 * wide / 4);
        let (Some((crest, crest_foot)), Some((trough, trough_foot))) = (up, down) else {
            panic!("{scale:?}: no ink a quarter or three quarters into the cell");
        };
        assert!(
            crest < trough && crest_foot < trough_foot,
            "{scale:?}: {up:?} and {down:?}"
        );
        for x in left..left + wide {
            for y in 0..frame.height() {
                assert_eq!(
                    frame.pixel(x, y),
                    frame.pixel(x + wide, y),
                    "{scale:?}: the second cell's wave is another at {x}, {y}"
                );
            }
        }
    }
}

// Across the letter and near its middle: an `x` is as tall as the
// small letters are, and the line is no more than a fifth of its
// height from half way up it.
#[test]
fn a_line_through_the_text_crosses_the_middle_of_a_small_letter() {
    for scale in SCALES {
        let through = FillKind::ThroughText {
            thickness: HAIRLINE,
        };
        let Some((alone, lined, cell)) = an_x_with_a_line(scale, through) else {
            return;
        };
        let Lined {
            line: (top, last),
            letter: (head, feet),
        } = read(&alone, &lined, cell);
        assert_eq!(last - top + 1, pixels_thick(HAIRLINE, scale), "{scale:?}");
        assert!(
            top > head && last < feet,
            "{scale:?}: {top} to {last} in {head} to {feet}"
        );
        let off = (top + last).abs_diff(head + feet);
        assert!(
            off * 5 <= (feet - head) * 2,
            "{scale:?}: the line {top} to {last}, the letter {head} to {feet}"
        );
    }
}

// A full block is every pixel of its cell: a line over it is seen on
// the line's own pixels and the block on the rest, and a fill of any
// kind under it is not seen at all.
#[test]
fn on_a_full_block_a_fill_over_the_text_is_its_own_pixels_and_one_under_it_is_none() {
    for scale in SCALES {
        for kind in [FillKind::Whole, FOOT, LEFT_EDGE, BORDER] {
            let under = on_the_cell(kind, RED_INK);
            let over = under.clone().over_text();
            for fill in [under, over] {
                let is_over = fill.over_text;
                let Some((frame, cell)) = character_with(scale, ('█', BLUE_INK), vec![fill])
                else {
                    return;
                };
                for y in 0..frame.height() {
                    for x in 0..frame.width() {
                        let wanted = if is_over && colors(kind, scale, cell, x, y) {
                            RED
                        } else if cell.holds(x, y) {
                            BLUE
                        } else {
                            WHITE
                        };
                        assert_eq!(
                            frame.pixel(x, y),
                            Some(wanted),
                            "{kind:?}, over: {is_over}, {scale:?}: {x}, {y}"
                        );
                    }
                }
            }
        }
    }
}

// The tail of a `g` reaches the rows an underline is on: the line is
// whole across them, and the letter is as it was above.
#[test]
fn a_foot_over_the_text_is_drawn_over_a_letter_s_tail() {
    for scale in SCALES {
        let foot = on_the_cell(FOOT, RED_INK).over_text();
        let (Some((alone, cell)), Some((lined, _))) = (
            character_with(scale, ('g', BLACK), Vec::new()),
            character_with(scale, ('g', BLACK), vec![foot]),
        ) else {
            return;
        };
        let mut tail = 0_u32;
        for y in 0..alone.height() {
            for x in 0..alone.width() {
                if colors(FOOT, scale, cell, x, y) {
                    tail += u32::from(alone.pixel(x, y) != Some(WHITE));
                    assert_eq!(lined.pixel(x, y), Some(RED), "{scale:?}: {x}, {y}");
                } else {
                    assert_eq!(lined.pixel(x, y), alone.pixel(x, y), "{scale:?}: {x}, {y}");
                }
            }
        }
        assert!(tail > 0, "the tail reaches the line's rows at {scale:?}");
    }
}

// Of two fills over the text the later is over the earlier, as of
// two under it; and one over the text is over one under it wherever
// each is in the grid's list.
#[test]
fn fills_over_the_text_are_drawn_in_their_order_and_after_every_fill_under_it() {
    let scale = Scale(2.0);
    let fills = vec![
        on_the_cell(FillKind::Whole, BLACK).over_text(),
        on_the_cell(FOOT, RED_INK).over_text(),
        on_the_cell(FillKind::Whole, BLUE_INK),
    ];
    let Some((frame, cell)) = character_with(scale, ('█', BLUE_INK), fills) else {
        return;
    };
    for y in cell.top..cell.bottom {
        for x in cell.left..cell.right {
            let wanted = if colors(FOOT, scale, cell, x, y) {
                RED
            } else {
                [0, 0, 0, 255]
            };
            assert_eq!(frame.pixel(x, y), Some(wanted), "{x}, {y}");
        }
    }
}

// A block under a letter: the letter is drawn over it, in its own
// color, and the block shows round it. So is a line's fill that did
// not ask to be over the text: its kind alone puts it nowhere.
#[test]
fn a_cell_s_character_is_drawn_over_a_fill_of_any_kind_under_the_text() {
    for kind in [FillKind::Whole, FOOT, LEFT_EDGE, BORDER] {
        let letter = |fills| character_with(Scale(2.0), ('M', BLACK), fills);
        let fill = on_the_cell(kind, RED_INK);
        let (Some((alone, cell)), Some((over, _))) = (letter(Vec::new()), letter(vec![fill]))
        else {
            return;
        };
        let mut black = 0_u32;
        for y in cell.top..cell.bottom {
            for x in cell.left..cell.right {
                if alone.pixel(x, y) == Some([0, 0, 0, 255]) {
                    black += 1;
                    assert_eq!(over.pixel(x, y), alone.pixel(x, y), "{kind:?}: {x}, {y}");
                }
            }
        }
        assert!(black > 8, "the letter's own pixels, {black} of them");
    }
}

// A cursor on its pane's last column, the pane cutting that column
// in half: the fill shows inside the clip and nowhere past it, on
// either side of the text.
#[test]
fn a_fill_of_each_kind_is_drawn_only_inside_its_grid_s_clip() {
    let kinds = [FillKind::Whole, FOOT, LEFT_EDGE, BORDER];
    let fills = kinds.map(|kind| Fill::new(0, 0..1, RED_INK).of_kind(kind));
    let over = fills.clone().map(Fill::over_text);
    for fill in fills.into_iter().chain(over) {
        let what = format!("{fill:?}");
        let is_foot = fill.kind == FOOT;
        let scale = Scale(1.0);
        let Some((cell_points, pixels)) = whole_cell(scale) else {
            return;
        };
        let half = pixels.height / 2;
        let clip = Rect::new(
            0.0,
            0.0,
            cell_points.width,
            scale.points(f32_from_u32(half)),
        );
        let mut list = DrawList::new();
        list.clip(clip, |list| {
            list.cell_grid(CellGrid {
                origin: Point::new(0.0, 0.0),
                size: MENLO_SIZE,
                rows: Vec::new(),
                fills: vec![fill],
            });
        });
        let size = PixelSize {
            width: 2 * pixels.width,
            height: 2 * pixels.height,
        };
        let Some(frame) = capture_at(scale, size, &list) else {
            return;
        };
        for y in half..size.height {
            for x in 0..size.width {
                assert_eq!(frame.pixel(x, y), Some(WHITE), "{what}: {x}, {y}");
            }
        }
        if !is_foot {
            assert_eq!(frame.pixel(0, 0), Some(RED), "{what}: its top left shows");
        }
    }
}
