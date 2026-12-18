//! The overlay panel — one modal box drawn over a dimmed window.
//!
//! Several features share it: the shortcut cheat sheet (several
//! columns of headed rows, nothing selected), the command palette (a
//! search line, one column, a highlighted row) and a menu let down
//! from a point (one column, a highlighted row, no title). The app
//! decides the content;
//! this module decides where every string goes ([`layout()`], pure and
//! tested) and paints it.

mod layout;
mod paint;

use crate::renderer::Renderer;
use crate::ui::kit::measure;
use flux_types::{Color, Node, Rect, num};

pub use flux_types::{OverlayHit, OverlayPanel, OverlayRow, OverlaySection};
use layout::{Layout, PAD_ROWS, layout};
use paint::{Grid, Painter};

impl Renderer {
    /// How many body lines (headings, rows, blanks) an overlay with
    /// this shape can show in the current window. The palette uses it
    /// to decide how many results to pass.
    pub fn overlay_body_capacity(&self, has_query: bool, has_footer: bool) -> usize {
        let (_, max_rows) = self.overlay_max_cells();
        let fixed =
            PAD_ROWS * 2 + 2 + if has_query { 2 } else { 0 } + if has_footer { 2 } else { 0 };
        max_rows.saturating_sub(fixed)
    }

    /// The panel's grid on this screen, in pixels: the width of one
    /// column and the height of one row.
    fn overlay_grid(&self) -> (f32, f32) {
        let unit = (self.pt(measure::LABEL_PT) * measure::PANEL_UNIT_PER_TEXT)
            .round()
            .max(1.0);
        (unit, self.px(measure::PANEL_ROW).max(1.0))
    }

    /// The largest panel, in cells, that leaves a margin inside the window.
    fn overlay_max_cells(&self) -> (usize, usize) {
        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let window_h = num::f32_from_u32(self.gpu.surface_config.height) - self.content_top;
        let (unit, row_h) = self.overlay_grid();
        let cols = num::usize_from_f32(window_w / unit);
        let rows = num::usize_from_f32(window_h / row_h);
        (cols.saturating_sub(4).max(1), rows.saturating_sub(2).max(1))
    }

    /// What of the overlay the point (`x`, `y`), in pixels, is over.
    ///
    /// The panel is the parent and answers [`OverlayHit::Panel`]
    /// where no row is. Each row is a child, and the first one in
    /// the list is the one in front. A point outside the panel is
    /// [`OverlayHit::Outside`].
    pub fn overlay_hit(&self, x: f32, y: f32) -> OverlayHit {
        let Some(area) = self.overlay_rect else {
            return OverlayHit::Outside;
        };
        let tree = overlay_tree(area, &self.overlay_rows);
        let Some(hit) = tree.hit(x, y) else {
            return OverlayHit::Outside;
        };
        *hit
    }

    /// The middle of row `index` of the overlay on screen, in pixels:
    /// where a test clicks.
    #[doc(hidden)]
    pub fn overlay_row_center(&self, index: usize) -> Option<(f32, f32)> {
        self.overlay_rows
            .iter()
            .find(|(_, row)| *row == index)
            .map(|(rect, _)| (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5))
    }

    /// The row marked as under the pointer, if any.
    #[doc(hidden)]
    pub const fn overlay_hover(&self) -> Option<usize> {
        self.overlay_hover
    }

    /// The row the overlay on screen shows as selected, if any.
    pub fn overlay_selected(&self) -> Option<usize> {
        self.overlay_panel.as_ref().and_then(|panel| panel.selected)
    }

    /// Mark the row under the pointer (or none). True if that changed
    /// what is on screen.
    pub fn set_overlay_hover(&mut self, row: Option<usize>) -> bool {
        if self.overlay_hover == row {
            return false;
        }
        self.overlay_hover = row;
        match self.overlay_panel.clone() {
            // Rows for reading are not marked: nothing to draw again.
            Some(panel) if !panel.picks() => false,
            Some(panel) => {
                self.set_overlay(Some(&panel));
                true
            }
            None => false,
        }
    }

    /// Show `panel` over everything else, or hide it with `None`.
    pub fn set_overlay(&mut self, panel: Option<&OverlayPanel>) {
        let mut instances = std::mem::take(&mut self.overlay_instances);
        instances.clear();
        self.overlay_rows.clear();
        self.overlay_rect = None;
        let Some(panel) = panel else {
            self.overlay_panel = None;
            self.overlay_hover = None;
            self.overlay_instances = instances;
            self.rebuild_combined_buffer();
            return;
        };
        if self.overlay_panel.as_ref() != Some(panel) {
            self.overlay_panel = Some(panel.clone());
        }

        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let (max_cols, max_rows) = self.overlay_max_cells();
        let placed = layout(panel, max_cols, max_rows);
        let rect = self.overlay_place(&placed, panel);
        let (cell_w, cell_h) = self.overlay_grid();
        let grid = Grid {
            x: rect.x,
            y: rect.y,
            cell_w,
            cell_h,
        };

        let ui = self.ui.clone();
        let hover = self.overlay_hover;
        let mut canvas = self.canvas(&ui, &mut instances);
        // Dim everything behind (unless the panel asks not to).
        if !panel.clear_backdrop {
            canvas.fill(
                Rect::new(0.0, 0.0, window_w, window_h),
                Color::new(0.0, 0.0, 0.0, measure::SCRIM_ALPHA),
            );
        }
        canvas.panel(rect);
        let painter = Painter::new(&canvas, &placed, grid);
        painter.marks(&mut canvas, panel, hover);
        painter.search_field(&mut canvas);
        painter.runs(&mut canvas);

        self.overlay_rect = Some(rect);
        self.overlay_rows = placed
            .bars
            .iter()
            .map(|&(index, col, row, cells)| (grid.bar(col, row, cells), index))
            .collect();
        self.overlay_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Where `panel`, laid out as `placed`, goes in the window: let
    /// down from its point as a menu, held inside the window; else in
    /// the middle, or near the top for a search line, so that results
    /// growing or shrinking do not move it. On whole pixels: a box
    /// whose edge falls between two loses half of its border there.
    fn overlay_place(&self, placed: &Layout, panel: &OverlayPanel) -> Rect {
        let (cell_w, cell_h) = self.overlay_grid();
        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let panel_w = num::f32_from_usize(placed.cols) * cell_w;
        let panel_h = num::f32_from_usize(placed.rows) * cell_h;
        let (x, y) = if let Some((at_x, at_y)) = panel.menu_at {
            let x = num::f32_from_u32(at_x).min(window_w - panel_w).max(0.0);
            let y = num::f32_from_u32(at_y).min(window_h - panel_h);
            (x.floor(), y.max(self.content_top))
        } else {
            let x = ((window_w - panel_w) * 0.5).max(0.0).floor();
            let free_h = (window_h - self.content_top - panel_h).max(0.0);
            let y = if panel.query.is_some() {
                self.content_top + cell_h.min(free_h)
            } else {
                self.content_top + (free_h * 0.5).floor()
            };
            (x, y)
        };
        Rect::new(x, y.round(), panel_w.round(), panel_h.round())
    }
}

/// The panel as a parent, and each row as a child.
///
/// `rows` are in window coordinates, in the order they were listed.
/// A child sits inside the panel: its origin is the panel's top-left.
/// The first row is the one in front. The panel answers
/// [`OverlayHit::Panel`].
fn overlay_tree(area: Rect, rows: &[(Rect, usize)]) -> Node<OverlayHit> {
    let mut panel = Node::new(area, Some(OverlayHit::Panel));
    for (place, index) in rows.iter().rev() {
        panel.push(Node::new(
            Rect::new(
                place.x - area.x,
                place.y - area.y,
                place.width,
                place.height,
            ),
            Some(OverlayHit::Row(*index)),
        ));
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::overlay_tree;
    use flux_types::{OverlayHit, Rect};

    /// The first row in the list is in front of a later one, and
    /// both are in front of the panel. Outside the panel, nobody does.
    #[test]
    fn the_first_row_is_in_front_of_a_later_one_and_the_panel() {
        let area = Rect::new(100.0, 40.0, 400.0, 300.0);
        let first = Rect::new(120.0, 80.0, 200.0, 28.0);
        let later = Rect::new(200.0, 80.0, 200.0, 28.0);
        let tree = overlay_tree(area, &[(first, 1), (later, 4)]);
        assert_eq!(
            tree.hit(250.0, 90.0).copied(),
            Some(OverlayHit::Row(1)),
            "the first row, where the later one also lies"
        );
        assert_eq!(
            tree.hit(360.0, 90.0).copied(),
            Some(OverlayHit::Row(4)),
            "the later row, past the first"
        );
        assert_eq!(
            tree.hit(110.0, 50.0).copied(),
            Some(OverlayHit::Panel),
            "the panel"
        );
        assert_eq!(tree.hit(50.0, 90.0).copied(), None, "outside the panel");
        assert_eq!(
            tree.hit(first.x, first.y).copied(),
            Some(OverlayHit::Row(1)),
            "the first row's left and top edges"
        );
        assert_eq!(
            tree.hit(150.0, first.y + first.height).copied(),
            Some(OverlayHit::Panel),
            "the first row's bottom edge is the panel"
        );
    }
}
