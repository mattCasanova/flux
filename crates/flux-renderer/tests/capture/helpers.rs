use std::ops::Range;

use flux_color::Color;
use flux_drawlist::{Cell, CellGrid, CellRow, DrawList, Fill, Text};
use flux_font::{CellSize, Face, Font, Measure as _, Slant, TerminalFace, Weight};
use flux_math::num::whole_pixels;
use flux_math::{PixelSize, Point, Scale};
use flux_renderer::{Frame, Renderer};

pub(crate) const WHITE: [u8; 4] = [255, 255, 255, 255];

pub(crate) const RED: [u8; 4] = [255, 0, 0, 255];

pub(crate) const BLUE: [u8; 4] = [0, 0, 255, 255];

// The default settings' font. Every Mac has Menlo; where it is not
// installed another monospace family stands in, and these tests
// hold for any.
pub(crate) const MENLO: TerminalFace<'static> = TerminalFace {
    family: "Menlo",
    line_spacing: 1.2,
};

pub(crate) const MENLO_SIZE: f32 = 14.0;

pub(crate) const BLACK: Color = Color::new(0.0, 0.0, 0.0, 1.0);

pub(crate) const RED_INK: Color = Color::new(1.0, 0.0, 0.0, 1.0);

pub(crate) const BLUE_INK: Color = Color::new(0.0, 0.0, 1.0, 1.0);

pub(crate) const MENLO_FONT: Font = Font {
    face: Face::Mono,
    size: MENLO_SIZE,
    weight: Weight::Regular,
    slant: Slant::Upright,
};

pub(crate) const SCALES: [Scale; 3] = [Scale(1.0), Scale(1.5), Scale(2.0)];

pub(crate) fn capture(width: u32, height: u32, list: &DrawList) -> Option<Frame> {
    capture_at(Scale(1.0), PixelSize { width, height }, list)
}

pub(crate) fn capture_at(scale: Scale, size: PixelSize, list: &DrawList) -> Option<Frame> {
    capture_in(MENLO, scale, size, list)
}

pub(crate) fn capture_in(
    terminal: TerminalFace<'_>,
    scale: Scale,
    size: PixelSize,
    list: &DrawList,
) -> Option<Frame> {
    let mut renderer = flux_testgpu::or_skip(Renderer::headless(size, scale, terminal))?;
    Some(renderer.capture(Color::WHITE, list).expect("a capture"))
}

pub(crate) fn word(content: &str) -> Text {
    Text {
        content: content.to_owned(),
        origin: Point::new(10.0, 10.0),
        font: Font::ui(24.0, Weight::Regular),
        color: BLACK,
    }
}

pub(crate) fn dark_pixels(frame: &Frame, xs: Range<u32>, ys: Range<u32>) -> usize {
    ys.flat_map(|y| xs.clone().map(move |x| (x, y)))
        .filter(|&(x, y)| frame.pixel(x, y).is_some_and(|[red, ..]| red < 128))
        .count()
}

pub(crate) fn is_dark(frame: &Frame, x: u32, y: u32) -> bool {
    frame.pixel(x, y).is_some_and(|[red, ..]| red < 128)
}

pub(crate) fn area(frame: &Frame, xs: Range<u32>, ys: Range<u32>) -> Vec<Option<[u8; 4]>> {
    ys.flat_map(|y| xs.clone().map(move |x| (x, y)))
        .map(|(x, y)| frame.pixel(x, y))
        .collect()
}

pub(crate) fn is_inked(frame: &Frame, xs: Range<u32>, ys: Range<u32>) -> bool {
    area(frame, xs, ys)
        .iter()
        .any(|pixel| *pixel != Some(WHITE))
}

pub(crate) fn whole(pixels: f32) -> Option<u32> {
    ((pixels - pixels.round()).abs() < 1e-3).then(|| whole_pixels(pixels))
}

// The terminal's cell at `scale`, in points, and in pixels if it
// is whole ones.
pub(crate) fn cell_at(scale: Scale) -> Option<(CellSize, Option<PixelSize>)> {
    cell_in(MENLO, scale)
}

pub(crate) fn cell_in(
    terminal: TerminalFace<'_>,
    scale: Scale,
) -> Option<(CellSize, Option<PixelSize>)> {
    let size = PixelSize {
        width: 16,
        height: 16,
    };
    let renderer = flux_testgpu::or_skip(Renderer::headless(size, scale, terminal))?;
    let cell = renderer.cell(MENLO_SIZE);
    let pixels = whole(scale.pixels(cell.width))
        .zip(whole(scale.pixels(cell.height)))
        .map(|(width, height)| PixelSize { width, height });
    Some((cell, pixels))
}

// The terminal's cell at `scale`, in points and in the whole pixels
// it must be.
pub(crate) fn whole_cell(scale: Scale) -> Option<(CellSize, PixelSize)> {
    let (cell, pixels) = cell_at(scale)?;
    Some((
        cell,
        pixels.unwrap_or_else(|| panic!("{cell:?} is part pixels at {scale:?}")),
    ))
}

pub(crate) fn grid(origin: Point, rows: Vec<CellRow>) -> CellGrid {
    CellGrid {
        origin,
        size: MENLO_SIZE,
        rows,
        fills: Vec::new(),
    }
}

pub(crate) fn full_row(row: u16, character: char, columns: u16) -> CellRow {
    CellRow {
        row,
        cells: (0..columns)
            .map(|column| Cell::new(column, character, BLACK))
            .collect(),
    }
}

// The default settings' lines, and those of the settings the block
// elements were first seen wrong in: a cell three times as tall as
// its text, where a font's own block is a thin band.
pub(crate) const LINE_HEIGHTS: [f32; 2] = [1.2, 3.0];

// Half a pixel past the 55th, at each of `SCALES`: the grid's corner
// goes to pixel 56.
pub(crate) const BETWEEN_PIXELS: f32 = 55.5;
pub(crate) const NEAREST: u32 = 56;

// For what turns on neither the scale nor the line height: the cell
// a font's own block is furthest from filling.
pub(crate) const TALL: (TerminalFace<'static>, Scale) = (
    TerminalFace {
        line_spacing: 3.0,
        ..MENLO
    },
    Scale(2.0),
);

pub(crate) fn faces() -> impl Iterator<Item = (TerminalFace<'static>, Scale)> {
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
pub(crate) fn drawn(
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

// Whether a font on this machine has `character`, which is two
// cells wide: where none has, the box drawn for it is one.
pub(crate) fn has_wide(character: char) -> bool {
    let size = PixelSize {
        width: 16,
        height: 16,
    };
    let Some(renderer) = flux_testgpu::or_skip(Renderer::headless(size, Scale(2.0), MENLO)) else {
        return false;
    };
    let wide = renderer.width(&character.to_string(), MENLO_FONT);
    let has = wide > 1.25 * renderer.cell(MENLO_SIZE).width;
    if !has {
        eprintln!("skipped: no font on this machine has {character}");
    }
    has
}

pub(crate) fn row_of(row: u16, characters: &str, ink: Color) -> CellRow {
    CellRow {
        row,
        cells: (0_u16..)
            .zip(characters.chars())
            .filter(|&(_, character)| character != ' ')
            .map(|(column, character)| Cell::new(column, character, ink))
            .collect(),
    }
}

// Which cell of the grid a pixel is in, and where in that cell.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InCell {
    pub(crate) column: u32,
    pub(crate) row: u32,
    pub(crate) x: u32,
    pub(crate) y: u32,
}

pub(crate) fn in_cell(x: u32, y: u32, cell: PixelSize) -> Option<InCell> {
    let (across, down) = (x.checked_sub(NEAREST)?, y.checked_sub(NEAREST)?);
    Some(InCell {
        column: across / cell.width,
        row: down / cell.height,
        x: across % cell.width,
        y: down % cell.height,
    })
}
