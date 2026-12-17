//! A block or box character drawn by rule (see `ruled`), placed on
//! exactly the pixels its cell's own background covers.
//!
//! The shapes are measured on the cell's span of whole pixels, and
//! their edges inside the cell are whole pixels. An edge on the cell's
//! own edge is not: it is the very number the cell's background is
//! drawn with. The GPU moves a corner to its own grid of fractions of
//! a pixel before it asks which pixel centers a quad covers, so an
//! edge a thousandth of a pixel past a half counts as on the half: no
//! sum here can say which pixel it gives such an edge, but it gives
//! the same number the same pixel every time.

use super::ruled::{self, Shape};
use super::{CellAt, PaneCells};
use crate::core::CellInstance;
use flux_types::{Color, num, tinted};

/// The first whole pixel whose center is at or past `edge`. The GPU
/// fills a pixel when its center is inside a quad, a center on the
/// left or top edge in and one on the right or bottom edge out (no
/// multisampling), so a quad from `a` to `b` covers the pixels from
/// `pixel_edge(a)` up to and not including `pixel_edge(b)`, but where
/// the GPU's own grid moves an edge onto a half (see the module's
/// head). Rounding would differ at a half: it moves the edge a pixel
/// on, and leaves out a pixel the background covers.
fn pixel_edge(edge: f32) -> f32 {
    (edge - 0.5).ceil()
}

/// Where the run `[from, to)` of a span of `span` whole pixels lies on
/// one axis of the screen: its quad's start and size there. `start` is
/// the span's first pixel, and `cell` the cell's own start and size,
/// as its background is drawn. A side on the span's edge is the cell's
/// edge (the cell's own numbers, so the sum the GPU makes is the sum it
/// makes for the background); a side inside is a whole pixel.
fn along(run: [u32; 2], span: u32, start: f32, cell: [f32; 2]) -> [f32; 2] {
    let [from, to] = run;
    let [edge, size] = cell;
    let inner = |at: u32| start + num::f32_from_u32(at);
    match (from == 0, to == span) {
        (true, true) => [edge, size],
        (true, false) => [edge, inner(to) - edge],
        // A whole pixel and the size to the cell's far edge from it:
        // added up again they are that edge, exactly.
        (false, true) => [inner(from), (edge + size) - inner(from)],
        (false, false) => [inner(from), num::f32_from_u32(to - from)],
    }
}

/// How thick a light line is, in whole pixels, in cells `cell_w`
/// pixels wide: an eighth of the cell, at least one. Worked out once
/// for a pane from the cell's own width, not from each cell's snapped
/// span (which is a pixel wider in some columns than in others), so
/// every line of the pane is as thick as every other.
pub(super) fn light_stroke(cell_w: f32) -> u32 {
    num::u32_from_f32((cell_w / 8.0).round()).max(1)
}

/// The color a shape is drawn in: the text color, or a shade's share
/// of it laid over the background behind it, opaque.
fn shape_color(shape: &Shape, fg: Color, bg: Color) -> Color {
    if shape.share >= 1.0 {
        return fg;
    }
    tinted(bg, Color::new(fg.r, fg.g, fg.b, shape.share))
}

impl PaneCells {
    /// `character` drawn by rule in the cell at `at`, `ink` being its
    /// text color and the background behind it: solid rectangles on
    /// the pixels the cell's background covers. `None` when the rules
    /// do not draw it: the font does.
    pub(super) fn ruled(
        &self,
        character: char,
        at: CellAt<'_>,
        ink: [Color; 2],
    ) -> Option<impl Iterator<Item = CellInstance> + use<>> {
        if !ruled::may_draw(character) {
            return None;
        }
        let width = self.cell_w * num::f32_from_usize(at.span);
        let (left, top) = (pixel_edge(at.x), pixel_edge(at.y));
        let [span_w, span_h] = [
            num::u32_from_f32(pixel_edge(at.x + width) - left),
            num::u32_from_f32(pixel_edge(at.y + self.cell_h) - top),
        ];
        let shapes = ruled::shapes(character, [span_w, span_h], self.light)?;
        let [fg, bg] = ink;
        let (cell_x, cell_y) = ([at.x, width], [at.y, self.cell_h]);
        let solid = move |shape: Shape| {
            let [x, w] = along([shape.left, shape.right], span_w, left, cell_x);
            let [y, h] = along([shape.top, shape.bottom], span_h, top, cell_y);
            CellInstance::solid([x, y], [w, h], shape_color(&shape, fg, bg))
        };
        Some(shapes.into_iter().flatten().map(solid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An edge on a pixel's center takes that pixel; one a hair past
    /// it does not. At a half a rounded edge is a pixel on: the
    /// background quad holds pixel 8 from 8.5, and so must the span.
    #[test]
    fn an_edge_takes_the_pixels_whose_centers_it_covers() {
        let pixel = |edge| num::u32_from_f32(pixel_edge(edge));
        for (edge, want) in [
            (8.5, 8),
            (8.49, 8),
            (8.51, 9),
            (9.0, 9),
            (84.5, 84),
            (16.857, 17),
            (0.0, 0),
        ] {
            assert_eq!(pixel(edge), want, "edge {edge}");
        }
        assert_ne!(
            pixel(8.5),
            num::u32_from_f32(8.5_f32.round()),
            "round is a pixel on"
        );
    }

    /// A run that fills the span is the cell's own start and size; one
    /// that reaches a side of the span starts or ends on the cell's own
    /// edge, to the last bit, added up as the GPU adds a quad's corner;
    /// a run inside is whole pixels.
    #[test]
    fn a_side_on_the_span_edge_is_the_cell_edge() {
        let (start, cell) = (59.0, [59.072_266, 8.428_711]);
        let bits = |run| along(run, 9, start, cell).map(f32::to_bits);
        let ends = |run| {
            let [x, w] = along(run, 9, start, cell);
            [x, x + w].map(f32::to_bits)
        };
        let far = cell[0] + cell[1];
        assert_eq!(bits([0, 9]), cell.map(f32::to_bits), "the whole span");
        assert_eq!(
            ends([4, 9]),
            [63.0, far].map(f32::to_bits),
            "to the far edge"
        );
        assert_eq!(
            ends([0, 4]),
            [cell[0], 63.0].map(f32::to_bits),
            "from the near edge"
        );
        assert_eq!(bits([2, 5]), [61.0, 3.0].map(f32::to_bits), "inside");
    }

    /// An eighth of the cell, rounded, and never less than one: 2 at
    /// the default cell (16.857 wide), 1 at a cell 11.6 wide, where a
    /// snapped span of 12 would say 2.
    #[test]
    fn a_light_line_is_an_eighth_of_the_cell() {
        let got: Vec<u32> = [16.857, 11.6, 12.0, 7.0, 3.0, 40.0, 0.0]
            .into_iter()
            .map(light_stroke)
            .collect();
        assert_eq!(got, [2, 1, 2, 1, 1, 5, 1]);
    }

    /// A shade is its share of the text color over the background,
    /// opaque; anything in the full text color is that color as it is.
    #[test]
    fn a_shade_is_its_share_of_the_text_color_over_the_background() {
        let fg = Color::new(1.0, 0.5, 0.0, 1.0);
        let bg = Color::new(0.0, 0.5, 1.0, 1.0);
        let shape = |share| Shape {
            left: 0,
            right: 1,
            top: 0,
            bottom: 1,
            share,
        };
        let quarter = shape_color(&shape(0.25), fg, bg);
        let want = Color::new(0.25, 0.5, 0.75, 1.0);
        let off = [
            quarter.r - want.r,
            quarter.g - want.g,
            quarter.b - want.b,
            quarter.a - want.a,
        ];
        assert!(off.iter().all(|o| o.abs() < 1e-6), "{quarter:?}");
        assert_eq!(shape_color(&shape(1.0), fg, bg), fg);
    }
}
