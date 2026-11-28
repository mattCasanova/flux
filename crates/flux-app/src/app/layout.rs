//! Window layout — padding, grid dimensions, resize, DPI change.
//!
//! All math that turns a window size into a grid size lives here, plus
//! the event handlers that react to the window changing. `handle_resize`
//! and `handle_scale_change` call into `apply_window_layout` after
//! reconfiguring the renderer's surface so the grid follows the window.

use std::sync::Arc;
use winit::window::Window;

use super::App;

impl App {
    /// Recompute the grid dimensions from the current window size, accounting
    /// for padding and whether Flux chrome is currently reserving rows. Called
    /// on startup, window resize, scale change, and raw-mode transitions.
    pub(super) fn apply_window_layout(&mut self) {
        // Chrome regions: titlebar strip on top, sidebar on the left.
        let titlebar_h = self.titlebar_height_px();
        let sidebar_w = self.sidebar_width_px();
        let Some(window) = &self.window else { return };
        let Some(renderer) = &mut self.renderer else {
            return;
        };

        let inner_size = window.inner_size();
        let metrics = renderer.cell_metrics();
        let pad_x = padding_x(&self.config, window);
        let pad_y = padding_y(&self.config, window);
        // Search bar / notices anchor below the titlebar.
        renderer.set_content_top(titlebar_h);
        let usable_w = (inner_size.width as f32 - pad_x * 2.0 - sidebar_w).max(0.0);
        let usable_h = (inner_size.height as f32 - pad_y * 2.0 - titlebar_h).max(0.0);
        let content =
            flux_types::Rect::new(sidebar_w + pad_x, titlebar_h + pad_y, usable_w, usable_h);
        let cell_w = metrics.width;
        let cell_h = metrics.height;

        // Lay the pane tree out over the content rect. Each pane is a
        // self-contained mini terminal: its own input bar (divider +
        // editor lines) occupies the BOTTOM of its viewport unless an
        // alt-screen program owns it — so chrome changes in one pane
        // never resize its neighbors (per-split input, dogfood 08-23).
        if let Some(tab) = self.mux.focused_tab_mut() {
            tab.root.layout(content);
            for pane in tab.root.panes_mut() {
                let alt = pane.terminal.is_alt_screen();
                // Top rule + input lines + bottom rule (Claude-style box).
                let chrome_rows = if alt { 0 } else { 2 + pane.input.line_count() };
                pane.chrome = (alt, pane.input.line_count());
                let cols = ((pane.viewport.width / cell_w) as usize).max(1);
                let total_rows = ((pane.viewport.height / cell_h) as usize).max(1);
                let rows = total_rows.saturating_sub(chrome_rows).max(1);
                if pane.terminal.cols() != cols || pane.terminal.rows() != rows {
                    pane.resize_grid(cols, rows);
                }
            }
        }
        self.update_pane_frames();

        // The panel spans the window height — rebuild on layout so a
        // resize doesn't leave it stale. Same for the titlebar strip.
        self.update_titlebar();
        self.update_sidebar();
    }

    /// Titlebar strip height in physical pixels.
    pub(super) fn titlebar_height_px(&self) -> f32 {
        let scale = self
            .window
            .as_ref()
            .map(|w| w.scale_factor() as f32)
            .unwrap_or(1.0);
        crate::app::TITLEBAR_LOGICAL_H * scale
    }

    /// Redraw the titlebar strip (bg + persistent buttons). The toggle
    /// button sits right of the traffic lights (~78 logical px).
    pub(super) fn update_titlebar(&mut self) {
        let height = self.titlebar_height_px();
        let scale = self
            .window
            .as_ref()
            .map(|w| w.scale_factor() as f32)
            .unwrap_or(1.0);
        if let Some(renderer) = &mut self.renderer {
            renderer.set_titlebar(height, 78.0 * scale);
        }
    }

    /// Sidebar width in physical pixels (0 when hidden).
    pub(super) fn sidebar_width_px(&self) -> f32 {
        if !self.sidebar_visible {
            return 0.0;
        }
        let scale = self
            .window
            .as_ref()
            .map(|w| w.scale_factor() as f32)
            .unwrap_or(1.0);
        self.config.sidebar.width * scale
    }

    /// Content rect (pixels) the pane tree is laid out in — same math
    /// as `apply_window_layout`, for callers that only need the rect.
    pub(super) fn content_rect(&self) -> Option<flux_types::Rect> {
        let window = self.window.as_ref()?;
        let renderer = self.renderer.as_ref()?;
        let inner_size = window.inner_size();
        let pad_x = padding_x(&self.config, window);
        let pad_y = padding_y(&self.config, window);
        let _ = renderer;
        let sidebar_w = self.sidebar_width_px();
        let titlebar_h = self.titlebar_height_px();
        let usable_w = (inner_size.width as f32 - pad_x * 2.0 - sidebar_w).max(0.0);
        let usable_h = (inner_size.height as f32 - pad_y * 2.0 - titlebar_h).max(0.0);
        Some(flux_types::Rect::new(
            sidebar_w + pad_x,
            titlebar_h + pad_y,
            usable_w,
            usable_h,
        ))
    }

    /// True when any pane's chrome inputs (alt-screen state, editor
    /// line count) differ from the last layout — relayout needed.
    pub(super) fn chrome_dirty(&self) -> bool {
        self.mux.focused_tab().is_some_and(|tab| {
            tab.root
                .panes()
                .iter()
                .any(|pane| pane.chrome != (pane.terminal.is_alt_screen(), pane.input.line_count()))
        })
    }

    /// Push split dividers + focused accent to the renderer.
    pub(super) fn update_pane_frames(&mut self) {
        let Some(content) = self.content_rect() else {
            return;
        };
        let (gutters, focused) = match self.mux.focused_tab() {
            Some(tab) => {
                let mut g = Vec::new();
                tab.root.dividers(content, &mut g);
                (g, tab.focused_pane().map(|p| p.viewport))
            }
            None => (Vec::new(), None),
        };
        if let Some(renderer) = &mut self.renderer {
            renderer.set_pane_frames(&gutters, focused);
        }
    }

    pub(super) fn handle_resize(&mut self, width: u32, height: u32) {
        // Reconfigure surface + resize grid + render — all in the same event.
        // Presenting a frame before returning from the resize handler prevents
        // the compositor from stretching a stale frame.
        if let Some(renderer) = &mut self.renderer {
            renderer.resize(width, height);
        }

        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        self.refresh_overlay();

        let renderer = self.renderer.as_mut().expect("renderer not initialized");
        if let Err(e) = renderer.render() {
            log::error!("Resize render error: {}", e);
        }
    }

    /// Grow or shrink the text by `steps` points (`font_bigger` /
    /// `font_smaller`).
    pub(super) fn step_font_size(&mut self, steps: i32) {
        self.set_font_size(stepped_font_size(self.font_size, steps));
    }

    /// Change the text size for this session and re-fit every pane.
    pub(super) fn set_font_size(&mut self, points: f32) {
        if points == self.font_size {
            return;
        }
        let scale_factor = self
            .window
            .as_ref()
            .map(|w| w.scale_factor() as f32)
            .unwrap_or(1.0);
        // Only remember the size once the screen really shows it; a
        // failed rebuild must not leave the two disagreeing.
        if self.rebuild_font(points, scale_factor) {
            self.font_size = points;
            log::info!("Font size: {points}pt");
        }
    }

    pub(super) fn handle_scale_change(&mut self, scale_factor: f32) {
        log::info!("Scale factor changed to {}", scale_factor);
        self.rebuild_font(self.font_size, scale_factor);
    }

    /// Re-rasterize the glyph atlas at `points` and this scale, then
    /// re-fit the grid: cells changed size, so every pane's rows and
    /// columns do too. False (and logged) if the rebuild failed —
    /// nothing on screen changed.
    fn rebuild_font(&mut self, points: f32, scale_factor: f32) -> bool {
        let font_size_px = points * scale_factor;
        let font_family = self.config.font.family.clone();
        let line_height = self.config.font.line_height;

        let Some(renderer) = &mut self.renderer else {
            return false;
        };
        if let Err(e) = renderer.rebuild_font(&font_family, font_size_px, line_height) {
            log::error!("Failed to rebuild font: {}", e);
            return false;
        }

        // Recalculate grid after font change
        if let Some(window) = &self.window {
            let size = window.inner_size();
            renderer.resize(size.width, size.height);
        }
        // The atlas is new: every glyph already placed points at the
        // old one. Rebuild everything that draws text, including the
        // pieces that normally skip unchanged content.
        renderer.hide_notice();
        self.close_confirm = None;
        self.last_sidebar = None;

        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        if matches!(self.popup, super::PopupState::Search) {
            self.refresh_search_ui();
        }
        self.refresh_overlay();
        self.request_redraw();
        true
    }
}

/// Smallest and largest text size the size keys will go to, in points.
const FONT_SIZE_RANGE: (f32, f32) = (6.0, 72.0);

/// `points` moved by `steps` whole points, kept inside
/// [`FONT_SIZE_RANGE`]. A size the config put outside the range is
/// left alone until a step moves it back toward the range.
fn stepped_font_size(points: f32, steps: i32) -> f32 {
    let (min, max) = FONT_SIZE_RANGE;
    let moved = points + steps as f32;
    if steps > 0 {
        moved.min(max.max(points))
    } else {
        moved.max(min.min(points))
    }
}

/// Horizontal padding resolved against the window's current scale
/// factor. Pulled out as a free helper so `apply_window_layout` can
/// compute both dimensions without calling `self.padding_*()` (which
/// borrows `self.window` and `self.config` simultaneously).
fn padding_x(config: &crate::config::FluxConfig, window: &Arc<Window>) -> f32 {
    let scale_factor = window.scale_factor() as f32;
    config.window.padding_horizontal * scale_factor
}

fn padding_y(config: &crate::config::FluxConfig, window: &Arc<Window>) -> f32 {
    let scale_factor = window.scale_factor() as f32;
    config.window.padding_vertical * scale_factor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_size_steps_by_whole_points() {
        assert_eq!(stepped_font_size(14.0, 1), 15.0);
        assert_eq!(stepped_font_size(14.0, -1), 13.0);
        assert_eq!(stepped_font_size(13.5, 2), 15.5);
    }

    #[test]
    fn font_size_stops_at_the_limits() {
        assert_eq!(stepped_font_size(72.0, 1), 72.0);
        assert_eq!(stepped_font_size(71.5, 1), 72.0);
        assert_eq!(stepped_font_size(6.0, -1), 6.0);
        assert_eq!(stepped_font_size(6.5, -1), 6.0);
    }

    /// A config size outside the range is not yanked into it by a
    /// step in the wrong direction.
    #[test]
    fn a_size_outside_the_range_only_moves_toward_it() {
        assert_eq!(stepped_font_size(100.0, 1), 100.0);
        assert_eq!(stepped_font_size(100.0, -1), 99.0);
        assert_eq!(stepped_font_size(4.0, -1), 4.0);
        assert_eq!(stepped_font_size(4.0, 1), 5.0);
    }
}
