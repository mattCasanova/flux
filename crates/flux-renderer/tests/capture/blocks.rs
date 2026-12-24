use flux_color::Color;
use flux_drawlist::{Cell, CellGrid, CellRow, DrawList, Fill};
use flux_font::TerminalFace;
use flux_math::num::f32_from_u32;
use flux_math::{PixelSize, Point, Rect, Scale};
use flux_renderer::Frame;

use crate::helpers::{
    BLUE, BLUE_INK, MENLO, MENLO_SIZE, RED, RED_INK, SCALES, WHITE, area, capture_in, cell_in,
    is_inked,
};

// The default settings' lines, and those of the settings the block
// elements were first seen wrong in: a cell three times as tall as
// its text, where a font's own block is a thin band.
const LINE_HEIGHTS: [f32; 2] = [1.2, 3.0];

// Half a pixel past the 55th, at each of `SCALES`: the grid's corner
// goes to pixel 56.
const BETWEEN_PIXELS: f32 = 55.5;
const NEAREST: u32 = 56;

// Claude Code's mascot, the picture the block elements were seen
// wrong in: each row from the grid's first column.
const MASCOT: [&str; 3] = [" ▐▛███▜▌", "▝▜█████▛▘", "  ▘▘ ▝▝"];
const MASCOT_COLUMNS: u16 = 9;

// Every block element, a cell each.
const EVERY_BLOCK: std::ops::RangeInclusive<char> = '\u{2580}'..='\u{259f}';

const ORANGE: Color = Color::new(1.0, 0.5, 0.0, 1.0);
const SHADES: [(char, f32); 3] = [('░', 0.25), ('▒', 0.5), ('▓', 0.75)];

// For what turns on neither the scale nor the line height: the cell
// a font's own block is furthest from filling.
const TALL: (TerminalFace<'static>, Scale) = (
    TerminalFace {
        line_spacing: 3.0,
        ..MENLO
    },
    Scale(2.0),
);

fn faces() -> impl Iterator<Item = (TerminalFace<'static>, Scale)> {
    LINE_HEIGHTS.into_iter().flat_map(|line_spacing| {
        SCALES.into_iter().map(move |scale| {
            let terminal = TerminalFace {
                line_spacing,
                ..MENLO
            };
            (terminal, scale)
        })
    })
}

// The terminal's cell in pixels, and the frame of `rows` over
// `fills` in a grid whose corner is on pixel `NEAREST`, with a cell
// of white round the `columns` by `rows` cells it is given room for.
fn drawn(
    (terminal, scale): (TerminalFace<'_>, Scale),
    (columns, room): (u16, u16),
    rows: Vec<CellRow>,
    fills: Vec<Fill>,
) -> Option<(Frame, PixelSize)> {
    let (cell, pixels) = cell_in(terminal, scale)?;
    let pixels = pixels.unwrap_or_else(|| panic!("{cell:?} is part pixels at {scale:?}"));
    let mut list = DrawList::new();
    list.cell_grid(CellGrid {
        origin: Point::new(scale.points(BETWEEN_PIXELS), scale.points(BETWEEN_PIXELS)),
        size: MENLO_SIZE,
        rows,
        fills,
    });
    let size = PixelSize {
        width: NEAREST + (u32::from(columns) + 1) * pixels.width,
        height: NEAREST + (u32::from(room) + 1) * pixels.height,
    };
    let frame = capture_in(terminal, scale, size, &list)?;
    Some((frame, pixels))
}

fn row_of(row: u16, characters: &str, ink: Color) -> CellRow {
    CellRow {
        row,
        cells: (0_u16..)
            .zip(characters.chars())
            .filter(|&(_, character)| character != ' ')
            .map(|(column, character)| Cell::new(column, character, ink))
            .collect(),
    }
}

fn every_block(look: fn(Cell) -> Cell) -> Vec<CellRow> {
    vec![CellRow {
        row: 0,
        cells: (0_u16..)
            .zip(EVERY_BLOCK)
            .map(|(column, character)| look(Cell::new(column, character, RED_INK)))
            .collect(),
    }]
}

// Which cell of the grid a pixel is in, and where in that cell.
#[derive(Clone, Copy, Debug)]
struct InCell {
    column: u32,
    row: u32,
    x: u32,
    y: u32,
}

fn in_cell(x: u32, y: u32, cell: PixelSize) -> Option<InCell> {
    let (across, down) = (x.checked_sub(NEAREST)?, y.checked_sub(NEAREST)?);
    Some(InCell {
        column: across / cell.width,
        row: down / cell.height,
        x: across % cell.width,
        y: down % cell.height,
    })
}

#[track_caller]
fn assert_pixels(frame: &Frame, what: &str, wanted: impl Fn(u32, u32) -> [u8; 4]) {
    for y in 0..frame.height() {
        for x in 0..frame.width() {
            assert_eq!(
                frame.pixel(x, y),
                Some(wanted(x, y)),
                "{what}: pixel {x}, {y}"
            );
        }
    }
}

// Upper left, upper right, lower left, lower right.
fn quadrants(character: char) -> [bool; 4] {
    match character {
        ' ' => [false, false, false, false],
        '█' => [true, true, true, true],
        '▐' => [false, true, false, true],
        '▌' => [true, false, true, false],
        '▛' => [true, true, true, false],
        '▜' => [true, true, false, true],
        '▝' => [false, true, false, false],
        '▘' => [true, false, false, false],
        other => panic!("{other} is no part of the mascot"),
    }
}

// The font's own block is shorter than its cell and soft at its
// sides: two rows of it show what is behind them between the rows,
// and two columns a faint line. With lines three times the text's
// size apart it is a band a third of its cell.
#[test]
fn two_by_two_full_blocks_are_one_solid_rect_with_no_seam() {
    for face in faces() {
        let rows = vec![row_of(0, "██", RED_INK), row_of(1, "██", RED_INK)];
        let Some((frame, cell)) = drawn(face, (2, 2), rows, Vec::new()) else {
            return;
        };
        if face.0.line_spacing > 2.0 {
            assert!(cell.height > 4 * cell.width, "a tall cell: {cell:?}");
        }
        assert_pixels(&frame, &format!("{face:?}"), |x, y| {
            match in_cell(x, y, cell) {
                Some(at) if at.column < 2 && at.row < 2 => RED,
                Some(_) | None => WHITE,
            }
        });
    }
}

// A half is the first of its cell's pixels, the odd one left to the
// second, across and down: ink where a quadrant is on, and where it
// is off the color set behind the row, to the pixel.
#[test]
fn the_mascot_s_rows_are_ink_where_a_quadrant_is_on_and_the_background_where_it_is_off() {
    for face in faces() {
        let rows = (0_u16..)
            .zip(MASCOT)
            .map(|(row, characters)| row_of(row, characters, RED_INK))
            .collect();
        let fills = (0..3)
            .map(|row| Fill::new(row, 0..MASCOT_COLUMNS, BLUE_INK))
            .collect();
        let Some((frame, cell)) = drawn(face, (MASCOT_COLUMNS, 3), rows, fills) else {
            return;
        };
        let character = |at: InCell| {
            let row = MASCOT.get(usize::try_from(at.row).ok()?)?;
            let column = usize::try_from(at.column).ok()?;
            (at.column < u32::from(MASCOT_COLUMNS)).then(|| row.chars().nth(column).unwrap_or(' '))
        };
        assert_pixels(&frame, &format!("{face:?}"), |x, y| {
            let Some((at, character)) =
                in_cell(x, y, cell).and_then(|at| character(at).map(|character| (at, character)))
            else {
                return WHITE;
            };
            let right = usize::from(at.x >= cell.width / 2);
            let lower = usize::from(at.y >= cell.height / 2);
            if quadrants(character)[2 * lower + right] {
                RED
            } else {
                BLUE
            }
        });
    }
}

fn mixed(share: f32, ink: u8, behind: u8) -> f32 {
    f32::from(ink).mul_add(share, f32::from(behind) * (1.0 - share))
}

// A shade is its share of the text's color and the rest what is
// behind it, the sum the old Flux made of the two colors before it
// drew: here the GPU makes it, of what is really behind the cell. To
// a step of 255, as what is behind is whole bytes by then. Every
// pixel of the cell is that one color, so two shades side by side
// show no seam.
#[test]
fn a_shade_is_its_share_of_the_text_s_color_over_the_fill_behind_it() {
    for face in faces() {
        let rows = vec![row_of(0, " ░▒▓", RED_INK)];
        let fills = vec![Fill::new(0, 0..4, ORANGE.between(BLUE_INK))];
        let Some((frame, cell)) = drawn(face, (4, 1), rows, fills) else {
            return;
        };
        let behind = frame.pixel(NEAREST, NEAREST).expect("the fill alone");
        assert_ne!(behind, WHITE);
        for (column, (shade, share)) in (1_u32..).zip(SHADES) {
            let left = NEAREST + column * cell.width;
            let first = frame.pixel(left, NEAREST).expect("the shade");
            for (channel, (ink, under)) in RED.into_iter().zip(behind).enumerate() {
                let wanted = mixed(share, ink, under);
                let off = (f32::from(first[channel]) - wanted).abs();
                assert!(
                    off <= 1.0,
                    "{shade} in {face:?}: {first:?}, channel {channel} wanted {wanted}"
                );
            }
            let whole = area(
                &frame,
                left..left + cell.width,
                NEAREST..NEAREST + cell.height,
            );
            assert!(
                whole.iter().all(|pixel| *pixel == Some(first)),
                "{shade} in {face:?} is not one color"
            );
        }
    }
}

// Over no fill a shade is laid on the frame's own color.
#[test]
fn a_shade_with_no_fill_behind_it_is_laid_over_the_frame_s_own_color() {
    let rows = vec![row_of(0, "░▒▓", RED_INK)];
    let Some((frame, cell)) = drawn(TALL, (3, 1), rows, Vec::new()) else {
        return;
    };
    for (column, (shade, share)) in (0_u32..).zip(SHADES) {
        let pixel = frame
            .pixel(NEAREST + column * cell.width, NEAREST)
            .expect("the shade");
        for (channel, (ink, under)) in RED.into_iter().zip(WHITE).enumerate() {
            let off = (f32::from(pixel[channel]) - mixed(share, ink, under)).abs();
            assert!(off <= 1.0, "{shade}: {pixel:?}");
        }
    }
}

// A pane cuts its last row in half: the block shows inside the clip
// and nowhere past it.
#[test]
fn a_block_is_drawn_only_inside_its_grid_s_clip() {
    let (terminal, scale) = TALL;
    let Some((cell, pixels)) = cell_in(terminal, scale) else {
        return;
    };
    let pixels = pixels.unwrap_or_else(|| panic!("{cell:?} is part pixels"));
    let half = pixels.height / 2;
    let clip = Rect::new(0.0, 0.0, cell.width, scale.points(f32_from_u32(half)));
    let mut list = DrawList::new();
    list.clip(clip, |list| {
        list.cell_grid(CellGrid {
            origin: Point::new(0.0, 0.0),
            size: MENLO_SIZE,
            rows: vec![row_of(0, "██", RED_INK)],
            fills: Vec::new(),
        });
    });
    let size = PixelSize {
        width: 3 * pixels.width,
        height: 2 * pixels.height,
    };
    let Some(frame) = capture_in(terminal, scale, size, &list) else {
        return;
    };
    assert_pixels(&frame, "half a cell", |x, y| {
        if x < pixels.width && y < half {
            RED
        } else {
            WHITE
        }
    });
}

#[test]
fn every_block_element_in_bold_italic_is_the_same_pixels() {
    let in_look = |look| drawn(TALL, (32, 1), every_block(look), Vec::new());
    let (Some((plain, _)), Some((heavy, _))) =
        (in_look(|cell| cell), in_look(|cell| cell.bold().italic()))
    else {
        return;
    };
    let (width, height) = (plain.width(), plain.height());
    assert!(is_inked(&plain, 0..width, 0..height));
    assert_eq!(
        area(&heavy, 0..width, 0..height),
        area(&plain, 0..width, 0..height)
    );
}

// A block with a selector after it is a cluster, and the font's: in
// a cell three times as tall as its text the font's block leaves the
// cell's first rows clear, where the rule's fills them.
#[test]
fn a_block_in_a_cluster_is_left_to_the_font() {
    let cluster = CellRow {
        row: 0,
        cells: vec![Cell::new(0, "█\u{fe0e}", RED_INK)],
    };
    let Some((frame, cell)) = drawn(TALL, (1, 1), vec![cluster], Vec::new()) else {
        return;
    };
    let across = NEAREST..NEAREST + cell.width;
    assert!(is_inked(
        &frame,
        across.clone(),
        NEAREST..NEAREST + cell.height
    ));
    assert!(!is_inked(
        &frame,
        across,
        NEAREST..NEAREST + cell.height / 8
    ));
}
