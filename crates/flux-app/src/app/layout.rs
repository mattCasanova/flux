//! Window layout — padding, grid dimensions, resize, DPI change.
//!
//! All math that turns a window size into a grid size lives here, plus
//! the event handlers that react to the window changing. `handle_resize`
//! and `handle_scale_change` call into `apply_window_layout` after
//! reconfiguring the renderer's surface so the grid follows the window.

use super::App;
use flux_types::num;

mod least;

impl App {
    /// Recompute the grid dimensions from the current window size, accounting
    /// for padding and whether Flux chrome is currently reserving rows. Called
    /// on startup, window resize, scale change, and raw-mode transitions.
    pub(super) fn apply_window_layout(&mut self) {
        // Chrome regions: titlebar strip on top, sidebar on the left,
        // the footer strip at the foot.
        let titlebar_h = self.view.titlebar_height_px();
        let sidebar_w = self.sidebar_width_px();
        let footer = self.footer_rect();
        let screen = self.view.screen;
        let now = self.now();
        let Some(renderer) = &mut self.view.renderer else {
            return;
        };

        let inner_size = screen;
        let metrics = renderer.cell_metrics();
        let pad_x = padding_x(&self.prefs.config, screen.scale);
        let pad_y = padding_y(&self.prefs.config, screen.scale);
        // Search bar / notices anchor below the titlebar.
        renderer.set_content_top(titlebar_h);
        renderer.set_notice_area(
            sidebar_w,
            (num::f32_from_u32(inner_size.width) - sidebar_w).max(0.0),
        );
        let usable_w = (num::f32_from_u32(inner_size.width) - pad_x * 2.0 - sidebar_w).max(0.0);
        let mut usable_h =
            (num::f32_from_u32(inner_size.height) - pad_y * 2.0 - titlebar_h).max(0.0);
        if let Some(strip) = footer {
            usable_h = (usable_h - strip.height).max(0.0);
        }
        let content =
            flux_types::Rect::new(sidebar_w + pad_x, titlebar_h + pad_y, usable_w, usable_h);
        let bar = renderer.input_bar_measure();

        // Lay the pane tree out over the content rect. Each pane is a
        // self-contained mini terminal: its own input bar (divider +
        // editor lines) occupies the BOTTOM of its viewport unless an
        // alt-screen program owns it — so chrome changes in one pane
        // never resize its neighbors (per-split input, dogfood 08-23).
        let mut resized = Vec::new();
        if let Some(tab) = self.term.mux.focused_tab_mut() {
            tab.layout(content, screen.scale);
            for pane in tab.visible_panes_mut() {
                if fit_grid(pane, (metrics.width, metrics.height), &bar, now) {
                    resized.push(pane.id);
                }
            }
        }
        self.close_block_menu_on(&resized);
        self.update_pane_frames();

        // The panel spans the window height — rebuild on layout so a
        // resize doesn't leave it stale. Same for the titlebar strip.
        self.view.update_titlebar();
        self.update_sidebar();
        // The strip a notice sits in may have moved (sidebar shown or
        // hidden, window resized), its glyphs may be new (font change),
        // or what it says may have changed (another tab): draw it again.
        self.refresh_notice();
        // The settings page fills the same space the panes do.
        self.refresh_settings();
        // The footer strip lies along the panes' foot, or is gone.
        self.draw_footer();
        // The sidebar, the font or the scale may have changed the
        // room the panes must keep.
        self.hold_least_window_width();
    }

    /// How many pixels a point of the UI is: the screen's scale, and
    /// the size the UI's text is set to against the size it was
    /// designed at. (The terminal's text and the window's own
    /// measures, the title bar among them, go by the screen alone.)
    pub(crate) fn ui_scale(&self) -> f32 {
        self.view.screen.scale * self.prefs.config.ui.zoom()
    }

    /// Take the UI's font and size from the config: everything set
    /// in it is measured and drawn again.
    pub(crate) fn apply_ui_font(&mut self) {
        self.refuse_missing_ui_family();
        let ui_scale = self.ui_scale();
        let family = self.prefs.config.ui.font_family.clone();
        if let Some(renderer) = &mut self.view.renderer {
            renderer.set_ui_scale(ui_scale);
            renderer.set_ui_family(&family);
        }
        // Every glyph of the UI is a new size. The font is built
        // again, which empties the glyph store (or each size tried
        // would stay in it until it was full) and lays out and draws
        // everything that shows text: panels, an open menu, a notice.
        let scale_factor = self.view.screen.scale;
        if !self.rebuild_font(self.view.font_size, scale_factor) {
            self.sidebar.forget();
            self.apply_window_layout();
            self.update_display();
            self.update_input_display();
            self.refresh_overlay();
            self.view.request_redraw();
        }
    }

    /// The font the terminal's text is drawn in when the one the
    /// config names is not installed; None when it is drawn in the
    /// one named. The setting stays what the user wrote: the font
    /// drawn with is the renderer's to say.
    pub(crate) fn terminal_family_in_its_place(&self) -> Option<String> {
        let renderer = self.view.renderer.as_ref()?;
        let used = renderer.terminal_family();
        (!used.eq_ignore_ascii_case(&self.prefs.config.font.family)).then(|| used.to_string())
    }

    /// A terminal font named in the config that is not installed is
    /// not used: the renderer draws in a monospace font it knows
    /// (and logged both names), and a notice says so. For launch,
    /// and for when the config comes to name another family; not
    /// for every save or change of size while it is still missing.
    pub(crate) fn say_missing_terminal_family(&mut self) {
        if let Some(used) = self.terminal_family_in_its_place() {
            let asked = &self.prefs.config.font.family;
            self.flash_notice(
                format!("config: no font named \"{asked}\" is installed; using {used}"),
                flux_renderer::NoticeTone::Warning,
            );
        }
    }

    /// A UI font named in the config that is not installed is not
    /// used, here or later: the name is dropped (the system's font
    /// stays) and a notice says so. For launch; a save of the config
    /// is checked as it is read.
    pub(crate) fn refuse_missing_ui_family(&mut self) {
        let family = self.prefs.config.ui.font_family.trim().to_string();
        let missing = !family.is_empty()
            && self
                .view
                .renderer
                .as_ref()
                .is_some_and(|renderer| !renderer.has_font_family(&family));
        if missing {
            log::warn!("config: no font named \"{family}\" is installed; the UI uses the system's");
            self.prefs.config.ui.font_family.clear();
            self.flash_notice(
                format!(
                    "config: no font named \"{family}\" is installed; the UI uses the system's"
                ),
                flux_renderer::NoticeTone::Warning,
            );
        }
    }

    /// Sidebar width in physical pixels (0 when hidden).
    /// The width the panes make room for: the full panel, the rail,
    /// or nothing.
    pub(super) fn sidebar_width_px(&self) -> f32 {
        if !self.sidebar.visible {
            return 0.0;
        }
        if self.sidebar.as_rail {
            return self.view.sidebar_rail_px();
        }
        self.sidebar_full_px()
    }

    fn sidebar_full_px(&self) -> f32 {
        self.prefs.config.sidebar.width * self.view.screen.scale
    }

    /// The width the panel is drawn at, and takes the mouse over, at
    /// `now`: as [`Self::sidebar_width_px`], but a rail that is open
    /// reaches over the panes.
    pub(super) fn sidebar_drawn_px(&self, now: std::time::Instant) -> f32 {
        if !self.sidebar.visible {
            return 0.0;
        }
        if !self.sidebar.as_rail {
            return self.sidebar_full_px();
        }
        let (rail, full) = (self.view.sidebar_rail_px(), self.sidebar_full_px());
        (rail + (full.max(rail) - rail) * self.sidebar.rail.at(now)).round()
    }

    /// How far across the window the panel takes the mouse at `now`.
    /// A rail on its way open already has its full width — a pointer
    /// that outruns the opening is still on it. On its way closed it
    /// has what is drawn.
    pub(super) fn sidebar_reach_px(&self, now: std::time::Instant) -> f32 {
        if self.sidebar.visible && self.sidebar.as_rail && self.sidebar.rail.opening() {
            return self.sidebar_full_px().max(self.view.sidebar_rail_px());
        }
        self.sidebar_drawn_px(now)
    }

    /// Open the rail while the pointer is on the panel, close it
    /// when it is not; hold it open while a name is typed in it.
    /// Nothing to do for a full or hidden sidebar.
    pub(crate) fn aim_rail(&mut self) {
        if !(self.sidebar.visible && self.sidebar.as_rail) {
            return;
        }
        let now = self.now();
        // A drag that passes over the rail (begun in a pane, or a held
        // divider) is still that drag: it does not open the panel.
        let on_panel = self.sidebar.is_naming()
            || (!self.overlays.modal_open()
                && !self.mouse.in_a_drag()
                && self.pointer_on_sidebar());
        if on_panel != self.sidebar.rail.opening() {
            self.sidebar
                .rail
                .aim(on_panel, self.prefs.config.sidebar.animate, now);
            self.sidebar.rail_was_moving = true;
            self.update_sidebar();
            self.view.request_redraw();
        }
    }

    /// Switch the sidebar between the full panel and the rail
    /// (`sidebar_rail`), showing it if it was hidden.
    pub(super) fn toggle_sidebar_rail(&mut self) {
        self.end_sidebar_drag();
        self.sidebar.as_rail = !self.sidebar.as_rail || !self.sidebar.visible;
        self.sidebar.visible = true;
        self.sidebar.rail = crate::rail::Reveal::closed(self.now());
        self.sidebar.forget();
        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        self.view.request_redraw();
        // The pointer may be resting on it.
        self.aim_rail();
    }

    /// Push split dividers + focused accent to the renderer.
    pub(super) fn update_pane_frames(&mut self) {
        let (gutters, focused, bounds) = match self.term.mux.focused_tab() {
            Some(tab) => (tab.dividers(), focus_frame(tab), tab.content()),
            None => (Vec::new(), None, flux_types::Rect::new(0.0, 0.0, 0.0, 0.0)),
        };
        // The window's padding is inside the border: at the edge of
        // the panes' room it runs along the titlebar, the sidebar and
        // the window's own edge.
        // The footer strip's top is the panes' foot: the border runs
        // along it.
        let left = self.sidebar_width_px();
        let top = self.view.titlebar_height_px();
        let bottom = match self.footer_rect() {
            Some(strip) => strip.y,
            None => num::f32_from_u32(self.view.screen.height),
        };
        let outer = flux_types::Rect::new(
            left,
            top,
            (num::f32_from_u32(self.view.screen.width) - left).max(0.0),
            (bottom - top).max(0.0),
        );
        if let Some(renderer) = &mut self.view.renderer {
            renderer.set_pane_frames(&gutters, focused, bounds, outer);
        }
    }

    pub(super) fn handle_resize(&mut self, width: u32, height: u32) {
        // Reconfigure surface + resize grid + render — all in the same event.
        // Presenting a frame before returning from the resize handler prevents
        // the compositor from stretching a stale frame.
        self.view.screen.width = width;
        self.view.screen.height = height;
        if let Some(renderer) = &mut self.view.renderer {
            renderer.resize(width, height);
        }

        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        self.refresh_overlay();

        let Some(renderer) = self.view.renderer.as_mut() else {
            log::error!(
                "the window was resized to {width}x{height} before it had a renderer; nothing is drawn"
            );
            return;
        };
        match renderer.render() {
            Ok(()) => self.term.confirm_restore(),
            Err(e) => log::error!("Resize render error: {e}"),
        }
    }

    /// Grow or shrink the text by `steps` points (`font_bigger` /
    /// `font_smaller`).
    pub(super) fn step_font_size(&mut self, steps: i32) {
        self.set_font_size(stepped_font_size(self.view.font_size, steps));
    }

    /// Change the text size for this session and re-fit every pane.
    #[expect(
        clippy::float_cmp,
        reason = "asks whether this is the very size already shown; any other size, however close, is a change to make"
    )]
    pub(super) fn set_font_size(&mut self, points: f32) {
        if points == self.view.font_size {
            return;
        }
        let scale_factor = self.view.screen.scale;
        // Only remember the size once the screen really shows it; a
        // failed rebuild must not leave the two disagreeing.
        if self.rebuild_font(points, scale_factor) {
            self.view.font_size = points;
            log::info!("Font size: {points}pt");
        }
    }

    /// The font's family or line height changed in the config: draw
    /// with it. A failure is logged and the old font stays.
    pub(super) fn refit_font(&mut self) {
        let scale_factor = self.view.screen.scale;
        self.rebuild_font(self.view.font_size, scale_factor);
    }

    pub(super) fn handle_scale_change(&mut self, scale_factor: f32) {
        log::info!("Scale factor changed to {scale_factor}");
        self.view.screen.scale = scale_factor;
        let ui_scale = self.ui_scale();
        if let Some(renderer) = &mut self.view.renderer {
            renderer.set_ui_scale(ui_scale);
        }
        if !self.rebuild_font(self.view.font_size, scale_factor) {
            // The text keeps its old size (the failure is logged), but
            // the chrome is already measured at the new scale for
            // clicks: draw it there too, so the two agree.
            self.sidebar.forget();
            self.apply_window_layout();
            self.view.request_redraw();
        }
    }

    /// Re-rasterize the glyph atlas at `points` and this scale, then
    /// re-fit the grid: cells changed size, so every pane's rows and
    /// columns do too. False (and logged) if the rebuild failed —
    /// nothing on screen changed.
    fn rebuild_font(&mut self, points: f32, scale_factor: f32) -> bool {
        let font = flux_renderer::TerminalFont {
            family: &self.prefs.config.font.family,
            size: points * scale_factor,
            line_height: self.prefs.config.font.line_height,
        };
        let Some(renderer) = &mut self.view.renderer else {
            return false;
        };
        if let Err(e) = renderer.rebuild_font(font) {
            log::error!("Failed to rebuild font: {e}");
            return false;
        }

        // Recalculate grid after font change
        renderer.resize(self.view.screen.width, self.view.screen.height);
        // The atlas is new: every glyph already placed points at the
        // old one. Rebuild everything that draws text, including the
        // pieces that normally skip unchanged content.
        self.notices.drop_question();
        self.sidebar.forget();

        // Also redraws the notice with the new glyphs, or takes it down.
        self.apply_window_layout();
        self.update_display();
        self.update_input_display();
        if matches!(self.overlays.popup, super::PopupState::Search) {
            self.refresh_search_ui();
        }
        self.refresh_overlay();
        self.view.request_redraw();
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
/// borrows `self.view.window` and `self.prefs.config` simultaneously).
fn padding_x(config: &crate::config::FluxConfig, scale_factor: f32) -> f32 {
    config.window.padding_horizontal * scale_factor
}

pub(super) fn padding_y(config: &crate::config::FluxConfig, scale_factor: f32) -> f32 {
    config.window.padding_vertical * scale_factor
}

/// Where the focus ring of `tab` goes: around its focused leaf, pane
/// or surface. None on a page.
pub(super) fn focus_frame(tab: &crate::mux::Tab) -> Option<flux_types::Rect> {
    tab.focused_leaf().map(|leaf| leaf.viewport())
}

/// Fit `pane`'s grid to its viewport, cells `cell` (width, height)
/// big, over its input bar laid out by `bar` (none while a program has
/// the whole pane). What whole rows leave over goes above them, so the
/// output runs down to the bar; with no bar, the grid keeps the top.
/// True when the grid was resized.
fn fit_grid(
    pane: &mut crate::mux::Pane,
    (cell_w, cell_h): (f32, f32),
    bar: &flux_renderer::BarMeasure,
    now: std::time::Instant,
) -> bool {
    let boxless = pane.boxless();
    let bar_h = if boxless {
        0.0
    } else {
        bar.height(pane.input.line_count())
    };
    pane.chrome = (boxless, pane.input.line_count());
    let cols = num::usize_from_f32(pane.viewport.width / cell_w).max(1);
    let room = (pane.viewport.height - bar_h).max(0.0);
    let rows = num::usize_from_f32(room / cell_h).max(1);
    pane.grid_inset = if boxless {
        0.0
    } else {
        (room - num::f32_from_usize(rows) * cell_h).max(0.0)
    };
    let resized = pane.terminal.cols() != cols || pane.terminal.rows() != rows;
    if resized {
        pane.resize_grid(cols, rows, now);
    }
    resized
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
