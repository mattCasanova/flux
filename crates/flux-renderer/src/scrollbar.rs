//! Scrollbar overlay — `set_scrollbar`.
//!
//! A thin thumb (plus a faint track) down the right edge of the pane's
//! share of the window, past its padding, shown only while the viewport
//! is scrolled into history. Thumb
//! height is the visible fraction of history+screen; its position maps
//! `display_offset` onto the track (top = oldest, bottom = live tail).
//! Rebuilt from `set_pane_grid`, so it always agrees with what's painted.

use crate::core::CellInstance;
use crate::output::PaneView;
use crate::renderer::Renderer;
use flux_types::{Color, TerminalGrid, num};

impl Renderer {
    pub(crate) fn set_scrollbar(&mut self, pane_id: u64, grid: &TerminalGrid, view: PaneView) {
        let mut instances = self.pane_scrollbars.remove(&pane_id).unwrap_or_default();
        instances.clear();

        // Only while scrolled up, and only if there is history to show
        // (alt-screen grids report none).
        if grid.display_offset > 0 && grid.history_size > 0 && grid.rows > 0 {
            let cell_h = self.atlas.cell_height;
            let cell_w = self.atlas.cell_width;

            let area_y = view.origin[1];
            let area_h = num::f32_from_usize(grid.rows) * cell_h;

            // At the pane's edge, past its padding (at the window's
            // edge, or by the divider of a split), as far off the edge
            // as it is wide; never over the pane's last column.
            let width = (self.padding_x * 0.3).clamp(2.0, 5.0);
            let text_end = view.origin[0] + num::f32_from_usize(grid.cols) * cell_w;
            let x = (view.edge - 2.0 * width).max(text_end).round();

            let total = num::f32_from_usize(grid.history_size + grid.rows);
            let min_thumb = cell_h.max(12.0);
            let thumb_h = (area_h * num::f32_from_usize(grid.rows) / total)
                .max(min_thumb)
                .min(area_h);
            // 1.0 = scrolled to the oldest line, 0.0 = live tail.
            let up = num::f32_from_usize(grid.display_offset.min(grid.history_size))
                / num::f32_from_usize(grid.history_size);
            let thumb_y = area_y + (area_h - thumb_h) * (1.0 - up);

            let rect = |x: f32, y: f32, w: f32, h: f32, c: Color| CellInstance {
                position: [x, y],
                size: [w, h],
                glyph_uv: [0.0, 0.0, 0.0, 0.0],
                fg_color: [c.r, c.g, c.b, c.a],
                bg_color: [c.r, c.g, c.b, c.a],
                shape: [0.0; 4],
            };
            instances.push(rect(x, area_y, width, area_h, self.ui.scrollbar_track));
            instances.push(rect(x, thumb_y, width, thumb_h, self.ui.scrollbar_thumb));
        }

        self.pane_scrollbars.insert(pane_id, instances);
        // Not sent to the GPU here (the pane's own update follows and
        // sends everything): until it is, the buffer is behind.
        self.lists_unsent = true;
    }
}
