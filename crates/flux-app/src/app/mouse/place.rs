//! From a pixel to the pane and the cell under it.

use winit::dpi::PhysicalPosition;

use flux_types::CellPos;
use flux_types::num;

use super::super::App;

impl App {
    /// The focused pane's viewport, cell metrics, and bottom-anchor
    /// shift — everything pixel→cell mapping needs.
    fn focused_pane_geometry(&self) -> Option<(flux_types::Rect, f64, f64, usize, usize, usize)> {
        let renderer = self.renderer.as_ref()?;
        let pane = self.mux.focused_pane()?;
        let m = renderer.cell_metrics();
        Some((
            pane.viewport,
            f64::from(m.width),
            f64::from(m.height),
            renderer.pane_y_shift_rows(pane.id),
            pane.terminal.cols(),
            pane.terminal.rows(),
        ))
    }

    /// Which pane of the current tab a pixel lands in, if any.
    pub(in crate::app) fn pane_at_pixel(&self, pos: PhysicalPosition<f64>) -> Option<u64> {
        let tab = self.mux.focused_tab()?;
        tab.visible_panes().into_iter().find_map(|p| {
            let r = p.viewport;
            let inside = pos.x >= f64::from(r.x)
                && pos.x < f64::from(r.x + r.width)
                && pos.y >= f64::from(r.y)
                && pos.y < f64::from(r.y + r.height);
            inside.then_some(p.id)
        })
    }

    /// Map a physical pixel position to a cell of the FOCUSED pane's
    /// grid. Returns `None` outside that pane (padding, other panes,
    /// bottom-anchor blank space above the output, the input bar).
    pub(in crate::app) fn pixel_to_cell(&self, pos: PhysicalPosition<f64>) -> Option<CellPos> {
        let (vp, cell_w, cell_h, y_shift_rows, cols, rows) = self.focused_pane_geometry()?;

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
