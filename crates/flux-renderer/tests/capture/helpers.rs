use std::ops::Range;

use flux_color::Color;
use flux_drawlist::{Cell, CellGrid, CellRow, DrawList, Text};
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
