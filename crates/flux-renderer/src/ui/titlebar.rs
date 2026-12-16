//! Custom titlebar strip (macOS unified chrome): the native titlebar
//! is transparent and full-size-content, so this strip paints the
//! chrome color under the traffic lights and hosts the persistent
//! buttons — today, the sidebar panel toggle.

use crate::atlas::Icon;
use crate::renderer::Renderer;
use crate::ui::kit::{Canvas, measure};
use flux_types::{Point, Rect, num};

impl Renderer {
    /// The panel-toggle button's current clickable rect (physical px),
    /// set by `set_titlebar`.
    pub const fn titlebar_toggle_rect(&self) -> (f32, f32, f32, f32) {
        self.titlebar_toggle
    }

    /// Rebuild the titlebar strip. `height` is the strip height,
    /// `toggle_x` the button's left edge (both physical px — the app
    /// clears the traffic lights with it).
    pub fn set_titlebar(&mut self, height: f32, toggle_x: f32) {
        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let mut instances = std::mem::take(&mut self.titlebar_instances);
        instances.clear();

        if height > 0.0 {
            let ui = self.ui.clone();
            let mut canvas = Canvas::new(
                &mut self.atlas,
                &self.gpu.queue,
                self.ui_scale,
                &ui,
                &mut instances,
            );
            canvas.fill(Rect::new(0.0, 0.0, window_w, height), ui.titlebar_bg);
            // Hairline under the strip.
            canvas.fill(Rect::new(0.0, height - 1.0, window_w, 1.0), ui.divider);

            // The sidebar button, vertically centered. Sized in
            // points, so it is the same size next to the traffic
            // lights on any screen.
            let size = canvas.px(measure::TITLEBAR_ICON);
            let pad = canvas.px(measure::TITLEBAR_ICON_PAD);
            let gx = (toggle_x + pad).round();
            let gy = ((height - size) * 0.5).round();
            canvas.icon(Icon::PanelLeft, Point::new(gx, gy), size, ui.tab_text);
            self.titlebar_toggle = (gx - pad, 0.0, size + pad * 2.0, height);
        } else {
            self.titlebar_toggle = (0.0, 0.0, 0.0, 0.0);
        }

        self.titlebar_instances = instances;
        self.rebuild_combined_buffer();
    }
}
