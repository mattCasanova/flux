//! A block's dots, its menu's handle: Lucide's `ellipsis-vertical`,
//! three round dots one over another, drawn as shapes so they stand
//! upright and crisp whatever the terminal's font, at the right end of
//! a header row, a little in from the block's edge.

use flux_types::{Color, Rect, TerminalGrid, num};

use super::{HeadingLook, PaneCells};
use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::kit::Canvas;

/// The icon's square, in points.
const DOTS_PT: f32 = 16.0;

/// How far in from the block's right edge the dots stand, in points:
/// the block's own, apart from the window's padding.
const DOTS_INSET: f32 = 6.0;

/// Draw the dots on the row from `top`, `height` tall, standing in
/// from `right`, in `color`. Lucide draws them on a grid of 24: rings
/// of radius 1 at heights 5, 12 and 19, stroked 2 wide.
pub(super) fn draw_dots(canvas: &mut Canvas<'_>, right: f32, top: f32, height: f32, color: Color) {
    let size = canvas.px(DOTS_PT);
    let unit = size / 24.0;
    let radius = 2.0 * unit;
    let middle = right - canvas.px(DOTS_INSET) - radius;
    let square_top = top + (height - size) / 2.0;
    for center in [5.0, 12.0, 19.0] {
        let y = square_top + center * unit;
        let dot = Rect::new(middle - radius, y - radius, 2.0 * radius, 2.0 * radius);
        canvas.rounded(dot, radius, color);
    }
}

impl Renderer {
    /// Draw the hovered block's dots where `grid` says, on `pane`, in
    /// `look`'s color.
    pub(super) fn block_dots(
        &mut self,
        grid: &TerminalGrid,
        pane: &PaneCells,
        look: &HeadingLook,
        instances: &mut Vec<CellInstance>,
    ) {
        let Some(row) = grid.dots else {
            return;
        };
        let top = pane.row_y(row);
        if top + pane.cell_h > pane.bottom + 0.5 {
            return;
        }
        let right = pane.x + num::f32_from_usize(grid.cols) * pane.cell_w;
        let ui = self.ui.clone();
        let mut canvas = self.canvas(&ui, instances);
        draw_dots(&mut canvas, right, top, pane.cell_h, look.dots);
    }
}
