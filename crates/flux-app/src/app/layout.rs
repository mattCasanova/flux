//! Window layout — padding, grid dimensions, resize, DPI change.
//!
//! All math that turns a window size into a grid size lives here, plus
//! the event handlers that react to the window changing. `handle_resize`
//! and `handle_scale_change` call into `apply_window_layout` after
//! reconfiguring the renderer's surface so the grid follows the window.

use super::App;
use flux_types::num;

impl App {
    /// Recompute the grid dimensions from the current window size, accounting
    /// for padding and whether Flux chrome is currently reserving rows. Called
    /// on startup, window resize, scale change, and raw-mode transitions.
    pub(super) fn apply_window_layout(&mut self) {
        // Chrome regions: titlebar strip on top, sidebar on the left.
        let titlebar_h = self.titlebar_height_px();
        let sidebar_w = self.sidebar_width_px();
        let screen = self.screen;
        let Some(renderer) = &mut self.renderer else {
            return;
        };

        let inner_size = screen;
        let metrics = renderer.cell_metrics();
        let pad_x = padding_x(&self.config, screen.scale);
        let pad_y = padding_y(&self.config, screen.scale);
        // Search bar / notices anchor below the titlebar.
        renderer.set_content_top(titlebar_h);
        renderer.set_notice_area(
            sidebar_w,
            (num::f32_from_u32(inner_size.width) - sidebar_w).max(0.0),
        );
        let usable_w = (num::f32_from_u32(inner_size.width) - pad_x * 2.0 - sidebar_w).max(0.0);
        let usable_h = (num::f32_from_u32(inner_size.height) - pad_y * 2.0 - titlebar_h).max(0.0);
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
            tab.layout(content);
            for pane in tab.visible_panes_mut() {
                let alt = pane.terminal.is_alt_screen();
                // Top rule + input lines + bottom rule (Claude-style box).
                let chrome_rows = if alt { 0 } else { 2 + pane.input.line_count() };
                pane.chrome = (alt, pane.input.line_count());
                let cols = num::usize_from_f32(pane.viewport.width / cell_w).max(1);
                let total_rows = num::usize_from_f32(pane.viewport.height / cell_h).max(1);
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
        // The strip a notice sits in may have moved (sidebar shown or
        // hidden, window resized), its glyphs may be new (font change),
        // or what it says may have changed (another tab): draw it again.
        self.refresh_notice();
        // The settings page fills the same space the panes do.
        self.refresh_settings();
    }

    /// How many pixels a point of the UI is: the screen's scale, and
    /// the size the UI's text is set to against the size it was
    /// designed at. (The terminal's text and the window's own
    /// measures, the title bar among them, go by the screen alone.)
    pub(crate) fn ui_scale(&self) -> f32 {
        self.screen.scale * self.config.ui.zoom()
    }

    /// Take the UI's font and size from the config: everything set
    /// in it is measured and drawn again.
    pub(crate) fn apply_ui_font(&mut self) {
        self.refuse_missing_ui_family();
        let ui_scale = self.ui_scale();
        let family = self.config.ui.font_family.clone();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_ui_scale(ui_scale);
            renderer.set_ui_family(&family);
        }
        // Every glyph of the UI is a new size. The font is built
        // again, which empties the glyph store (or each size tried
        // would stay in it until it was full) and lays out and draws
        // everything that shows text: panels, an open menu, a notice.
        let scale_factor = self.screen.scale;
        if !self.rebuild_font(self.font_size, scale_factor) {
            self.forget_sidebar();
            self.apply_window_layout();
            self.update_display();
            self.update_input_display();
            self.refresh_overlay();
            self.request_redraw();
        }
    }

    /// A UI font named in the config that is not installed is not
    /// used, here or later: the name is dropped (the system's font
    /// stays) and a notice says so. For launch; a save of the config
    /// is checked as it is read.
    pub(crate) fn refuse_missing_ui_family(&mut self) {
        let family = self.config.ui.font_family.trim().to_string();
        let missing = !family.is_empty()
            && self
                .renderer
                .as_ref()
                .is_some_and(|renderer| !renderer.has_font_family(&family));
        if missing {
            log::warn!("config: no font named \"{family}\" is installed; the UI uses the system's");
            self.config.ui.font_family.clear();
            self.flash_notice(
                format!(
                    "config: no font named \"{family}\" is installed; the UI uses the system's"
                ),
                flux_renderer::NoticeTone::Warning,
            );
        }
    }

    /// Titlebar strip height in physical pixels.
    pub(super) fn titlebar_height_px(&self) -> f32 {
        let scale = self.screen.scale;
        crate::app::TITLEBAR_LOGICAL_H * scale
    }

    /// Redraw the titlebar strip (bg + persistent buttons). The toggle
    /// button sits right of the traffic lights (~78 logical px).
    pub(super) fn update_titlebar(&mut self) {
        let height = self.titlebar_height_px();
        let scale = self.screen.scale;
        if let Some(renderer) = &mut self.renderer {
            renderer.set_titlebar(height, 78.0 * scale);
        }
    }

    /// Sidebar width in physical pixels (0 when hidden).
    /// The width the panes make room for: the full panel, the rail,
    /// or nothing.
    pub(super) fn sidebar_width_px(&self) -> f32 {
        if !self.sidebar_visible {
            return 0.0;
        }
        if self.sidebar_rail {
            return self.sidebar_rail_px();
        }
        self.sidebar_full_px()
    }

    fn sidebar_full_px(&self) -> f32 {
        self.config.sidebar.width * self.screen.scale
    }

    fn sidebar_rail_px(&self) -> f32 {
        match &self.renderer {
            Some(renderer) => renderer.sidebar_rail_width(),
            None => 0.0,
        }
    }

    /// How far the rail is open at `now`, from 0 to 1. A full panel
    /// is always 1.
    pub(super) fn rail_open(&self, now: std::time::Instant) -> f32 {
        if self.sidebar_rail {
            self.rail.at(now)
        } else {
            1.0
        }
    }

    /// The width the panel is drawn at, and takes the mouse over, at
    /// `now`: as [`Self::sidebar_width_px`], but a rail that is open
    /// reaches over the panes.
    pub(super) fn sidebar_drawn_px(&self, now: std::time::Instant) -> f32 {
        if !self.sidebar_visible {
            return 0.0;
        }
        if !self.sidebar_rail {
            return self.sidebar_full_px();
        }
        let (rail, full) = (self.sidebar_rail_px(), self.sidebar_full_px());
        (rail + (full.max(rail) - rail) * self.rail.at(now)).round()
    }

    /// How far across the window the panel takes the mouse at `now`.
    /// A rail on its way open already has its full width — a pointer
    /// that outruns the opening is still on it. On its way closed it
    /// has what is drawn.
    pub(super) fn sidebar_reach_px(&self, now: std::time::Instant) -> f32 {
        if self.sidebar_visible && self.sidebar_rail && self.rail.opening() {
            return self.sidebar_full_px().max(self.sidebar_rail_px());
        }
        self.sidebar_drawn_px(now)
    }

    /// Open the rail while the pointer is on the panel, close it
    /// when it is not. Nothing to do for a full or hidden sidebar.
    pub(crate) fn aim_rail(&mut self) {
        if !(self.sidebar_visible && self.sidebar_rail) {
            return;
        }
        let now = self.now();
        // A drag that began in a pane and passes over the rail is
        // still that drag: it does not open the panel.
        let on_panel = !self.overlay_open() && !self.mouse.dragging() && self.pointer_on_sidebar();
        if on_panel != self.rail.opening() {
            self.rail.aim(on_panel, self.config.sidebar.animate, now);
            self.rail_was_moving = true;
            self.update_sidebar();
            self.request_redraw();
        }
    }

    /// Switch the sidebar between the full panel and the rail
    /// (`sidebar_rail`), showing it if it was hidden.
    pub(super) fn toggle_sidebar_rail(&mut self) {
        self.end_sidebar_drag();
        self.sidebar_rail = !self.sidebar_rail || !self.sidebar_visible;
        self.sidebar_visible = true;
        self.rail = crate::rail::Reveal::closed(self.now());
        self.forget_sidebar();
        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        self.request_redraw();
        // The pointer may be resting on it.
        self.aim_rail();
    }

    /// True when any pane's chrome inputs (alt-screen state, editor
    /// line count) differ from the last layout — relayout needed.
    pub(super) fn chrome_dirty(&self) -> bool {
        self.mux.focused_tab().is_some_and(|tab| {
            tab.visible_panes()
                .iter()
                .any(|pane| pane.chrome != (pane.terminal.is_alt_screen(), pane.input.line_count()))
        })
    }

    /// Push split dividers + focused accent to the renderer.
    pub(super) fn update_pane_frames(&mut self) {
        let (gutters, focused, bounds) = match self.mux.focused_tab() {
            Some(tab) => (
                tab.dividers(),
                tab.focused_pane().map(|p| p.viewport),
                tab.content(),
            ),
            None => (Vec::new(), None, flux_types::Rect::new(0.0, 0.0, 0.0, 0.0)),
        };
        // The window's padding is inside the border: at the edge of
        // the panes' room it runs along the titlebar, the sidebar and
        // the window's own edge.
        let left = self.sidebar_width_px();
        let top = self.titlebar_height_px();
        let outer = flux_types::Rect::new(
            left,
            top,
            (num::f32_from_u32(self.screen.width) - left).max(0.0),
            (num::f32_from_u32(self.screen.height) - top).max(0.0),
        );
        if let Some(renderer) = &mut self.renderer {
            renderer.set_pane_frames(&gutters, focused, bounds, outer);
        }
    }

    pub(super) fn handle_resize(&mut self, width: u32, height: u32) {
        // Reconfigure surface + resize grid + render — all in the same event.
        // Presenting a frame before returning from the resize handler prevents
        // the compositor from stretching a stale frame.
        self.screen.width = width;
        self.screen.height = height;
        if let Some(renderer) = &mut self.renderer {
            renderer.resize(width, height);
        }

        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        self.refresh_overlay();

        let Some(renderer) = self.renderer.as_mut() else {
            log::error!(
                "the window was resized to {width}x{height} before it had a renderer; nothing is drawn"
            );
            return;
        };
        match renderer.render() {
            Ok(()) => self.confirm_restore(),
            Err(e) => log::error!("Resize render error: {e}"),
        }
    }

    /// Grow or shrink the text by `steps` points (`font_bigger` /
    /// `font_smaller`).
    pub(super) fn step_font_size(&mut self, steps: i32) {
        self.set_font_size(stepped_font_size(self.font_size, steps));
    }

    /// Change the text size for this session and re-fit every pane.
    #[expect(
        clippy::float_cmp,
        reason = "asks whether this is the very size already shown; any other size, however close, is a change to make"
    )]
    pub(super) fn set_font_size(&mut self, points: f32) {
        if points == self.font_size {
            return;
        }
        let scale_factor = self.screen.scale;
        // Only remember the size once the screen really shows it; a
        // failed rebuild must not leave the two disagreeing.
        if self.rebuild_font(points, scale_factor) {
            self.font_size = points;
            log::info!("Font size: {points}pt");
        }
    }

    /// The font's family or line height changed in the config: draw
    /// with it. A failure is logged and the old font stays.
    pub(super) fn refit_font(&mut self) {
        let scale_factor = self.screen.scale;
        self.rebuild_font(self.font_size, scale_factor);
    }

    pub(super) fn handle_scale_change(&mut self, scale_factor: f32) {
        log::info!("Scale factor changed to {scale_factor}");
        self.screen.scale = scale_factor;
        let ui_scale = self.ui_scale();
        if let Some(renderer) = &mut self.renderer {
            renderer.set_ui_scale(ui_scale);
        }
        if !self.rebuild_font(self.font_size, scale_factor) {
            // The text keeps its old size (the failure is logged), but
            // the chrome is already measured at the new scale for
            // clicks: draw it there too, so the two agree.
            self.forget_sidebar();
            self.apply_window_layout();
            self.request_redraw();
        }
    }

    /// Re-rasterize the glyph atlas at `points` and this scale, then
    /// re-fit the grid: cells changed size, so every pane's rows and
    /// columns do too. False (and logged) if the rebuild failed —
    /// nothing on screen changed.
    fn rebuild_font(&mut self, points: f32, scale_factor: f32) -> bool {
        let font = flux_renderer::TerminalFont {
            family: &self.config.font.family,
            size: points * scale_factor,
            line_height: self.config.font.line_height,
        };
        let Some(renderer) = &mut self.renderer else {
            return false;
        };
        if let Err(e) = renderer.rebuild_font(font) {
            log::error!("Failed to rebuild font: {e}");
            return false;
        }

        // Recalculate grid after font change
        renderer.resize(self.screen.width, self.screen.height);
        // The atlas is new: every glyph already placed points at the
        // old one. Rebuild everything that draws text, including the
        // pieces that normally skip unchanged content.
        self.notices.drop_question();
        self.forget_sidebar();

        // Also redraws the notice with the new glyphs, or takes it down.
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
    let moved = points + num::f32_from_i32(steps);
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
fn padding_x(config: &crate::config::FluxConfig, scale_factor: f32) -> f32 {
    config.window.padding_horizontal * scale_factor
}

fn padding_y(config: &crate::config::FluxConfig, scale_factor: f32) -> f32 {
    config.window.padding_vertical * scale_factor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "text sizes step by whole points and stop at the ends of the range, so the results are exact"
    )]
    fn font_size_steps_by_whole_points() {
        assert_eq!(stepped_font_size(14.0, 1), 15.0);
        assert_eq!(stepped_font_size(14.0, -1), 13.0);
        assert_eq!(stepped_font_size(13.5, 2), 15.5);
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "text sizes step by whole points and stop at the ends of the range, so the results are exact"
    )]
    fn font_size_stops_at_the_limits() {
        assert_eq!(stepped_font_size(72.0, 1), 72.0);
        assert_eq!(stepped_font_size(71.5, 1), 72.0);
        assert_eq!(stepped_font_size(6.0, -1), 6.0);
        assert_eq!(stepped_font_size(6.5, -1), 6.0);
    }

    /// A config size outside the range is not yanked into it by a
    /// step in the wrong direction.
    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "text sizes step by whole points and stop at the ends of the range, so the results are exact"
    )]
    fn a_size_outside_the_range_only_moves_toward_it() {
        assert_eq!(stepped_font_size(100.0, 1), 100.0);
        assert_eq!(stepped_font_size(100.0, -1), 99.0);
        assert_eq!(stepped_font_size(4.0, -1), 4.0);
        assert_eq!(stepped_font_size(4.0, 1), 5.0);
    }
}
