//! The footer strip along the foot of the tab in front: where it is,
//! and the room it takes from the panes.

use flux_types::{Rect, num};

use super::App;
use crate::config::FluxConfig;

/// The fewest rows of cells the panes keep: below that the window has
/// no strip.
const LEAST_PANE_ROWS: f32 = 2.0;

impl App {
    /// Where the strip is: from the sidebar's edge to the window's
    /// right, a row of the UI tall, at the window's foot. A rail lies
    /// over it, as over the panes. `None` when there is no strip: it
    /// is turned off, no tab or the settings page is in front, there
    /// is no renderer, or the panes would keep under two rows of cells.
    pub(super) fn footer_rect(&self) -> Option<Rect> {
        if !self.prefs.config.footer.show
            || self.term.mux.focused_tab().is_none()
            || self.term.settings_shown()
        {
            return None;
        }
        let renderer = self.view.renderer.as_ref()?;
        let height = renderer.footer_height();
        let screen = self.view.screen;
        let window_h = num::f32_from_u32(screen.height);
        let pad_y = super::layout::padding_y(&self.prefs.config, screen.scale);
        let left = window_h - pad_y * 2.0 - self.view.titlebar_height_px() - height;
        if left < renderer.cell_metrics().height * LEAST_PANE_ROWS {
            return None;
        }
        let x = self.sidebar_width_px();
        let width = (num::f32_from_u32(screen.width) - x).max(0.0);
        Some(Rect::new(x, window_h - height, width, height))
    }

    /// A saved config turned the strip on or off: the panes take its
    /// room back, or give it.
    pub(super) fn show_footer_change(&mut self, old: &FluxConfig) {
        if self.prefs.config.footer != old.footer {
            self.apply_window_layout();
            self.update_display();
            self.update_input_display();
        }
    }
}
