//! From a pixel to the pane and the cell under it, and back.

use winit::dpi::PhysicalPosition;

use flux_types::CellPos;
use flux_types::num;

use super::super::App;
use crate::mux::Pane;

/// A pane's viewport, cell width and height, bottom-anchor shift in
/// rows, and grid columns and rows: everything pixel→cell mapping
/// needs.
type Geometry = (flux_types::Rect, f64, f64, usize, usize, usize);

impl App {
    /// The focused pane's geometry.
    fn focused_pane_geometry(&self) -> Option<Geometry> {
        self.geometry_of(self.term.mux.focused_pane()?)
    }

    /// `pane`'s geometry, as last drawn: its viewport from the top of
    /// its grid.
    fn geometry_of(&self, pane: &Pane) -> Option<Geometry> {
        let renderer = self.view.renderer.as_ref()?;
        let m = renderer.cell_metrics();
        let vp = pane.viewport;
        Some((
            flux_types::Rect::new(
                vp.x,
                vp.y + pane.grid_inset,
                vp.width,
                vp.height - pane.grid_inset,
            ),
            f64::from(m.width),
            f64::from(m.height),
            renderer.pane_y_shift_rows(pane.id),
            pane.terminal.cols(),
            pane.terminal.rows(),
        ))
    }

    /// The geometry of pane `id`, when it is on screen in the tab in
    /// front.
    fn shown_geometry(&self, id: u64) -> Option<Geometry> {
        let tab = self.term.mux.focused_tab()?;
        let pane = tab.visible_panes().into_iter().find(|pane| pane.id == id)?;
        self.geometry_of(pane)
    }

    /// Map a physical pixel position to a cell of the FOCUSED pane's
    /// grid. Returns `None` outside that pane (padding, other panes,
    /// bottom-anchor blank space above the output, the input bar).
    pub(in crate::app) fn pixel_to_cell(&self, pos: PhysicalPosition<f64>) -> Option<CellPos> {
        cell_at(self.focused_pane_geometry()?, pos)
    }

    /// As [`Self::pixel_to_cell`], for pane `id`, on screen in the tab
    /// in front.
    pub(in crate::app) fn pixel_to_cell_in(
        &self,
        id: u64,
        pos: PhysicalPosition<f64>,
    ) -> Option<CellPos> {
        cell_at(self.shown_geometry(id)?, pos)
    }

    /// The pixels of the cell at `at` of pane `id`'s grid, as drawn;
    /// with `on_bar`, the cell of that column on the header that
    /// sticks to the pane's top edge, drawn there whatever the shift.
    pub(in crate::app) fn cell_rect_in(
        &self,
        id: u64,
        at: CellPos,
        on_bar: bool,
    ) -> Option<flux_types::Rect> {
        let (vp, cell_w, cell_h, y_shift_rows, cols, rows) = self.shown_geometry(id)?;
        if at.col >= cols || at.row >= rows {
            return None;
        }
        let row = if on_bar { 0 } else { at.row + y_shift_rows };
        Some(flux_types::Rect::new(
            vp.x + num::f32_from_f64(num::f64_from_usize(at.col) * cell_w),
            vp.y + num::f32_from_f64(num::f64_from_usize(row) * cell_h),
            num::f32_from_f64(cell_w),
            num::f32_from_f64(cell_h),
        ))
    }

    /// Like `pixel_to_cell`, but clamps to the nearest edge cell so a
    /// drag past the boundary keeps extending the selection. Also
    /// reports which half of the cell the pointer is in.
    pub(super) fn pixel_to_cell_clamped(&self, pos: PhysicalPosition<f64>) -> (CellPos, bool) {
        let (vp, cell_w, cell_h, y_shift_rows, cols, rows) =
            self.focused_pane_geometry().unwrap_or((
                flux_types::Rect::new(0.0, 0.0, 0.0, 0.0),
                8.0,
                16.0,
                0,
                1,
                1,
            ));

        let x = (pos.x - f64::from(vp.x)).max(0.0);
        let y = (pos.y - f64::from(vp.y)).max(0.0);
        let col = num::usize_from_f64(x / cell_w).min(cols.saturating_sub(1));
        let visual_row = num::usize_from_f64(y / cell_h);
        let row = visual_row
            .saturating_sub(y_shift_rows)
            .min(rows.saturating_sub(1));
        let right_side = (x / cell_w).fract() >= 0.5;
        (CellPos { col, row }, right_side)
    }

    pub(super) fn pointer_in_right_half(&self, pos: PhysicalPosition<f64>) -> bool {
        self.pixel_to_cell_clamped(pos).1
    }
}

/// The cell at `pos` of a pane of `geometry`. None outside its grid
/// (padding, other panes, the bottom-anchor blank above the output,
/// the input bar).
fn cell_at(geometry: Geometry, pos: PhysicalPosition<f64>) -> Option<CellPos> {
    let (vp, cell_w, cell_h, y_shift_rows, cols, rows) = geometry;
    let x = pos.x - f64::from(vp.x);
    let y = pos.y - f64::from(vp.y);
    if x < 0.0 || y < 0.0 || x >= f64::from(vp.width) || y >= f64::from(vp.height) {
        return None;
    }

    let col = num::usize_from_f64(x / cell_w);
    let visual_row = num::usize_from_f64(y / cell_h);

    // Undo the bottom-anchor shift: visual row N shows grid row
    // N - y_shift_rows. Clicks in the blank space above the output
    // have no grid cell.
    let row = visual_row.checked_sub(y_shift_rows)?;

    if row >= rows || col >= cols {
        return None;
    }
    Some(CellPos { col, row })
}
