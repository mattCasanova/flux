//! Custom titlebar strip (macOS unified chrome): the native titlebar
//! is transparent and full-size-content, so this strip paints the
//! chrome color under the traffic lights and hosts the persistent
//! buttons — today, the sidebar panel toggle.

use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::kit;
use flux_types::{Color, Rect};

impl Renderer {
    /// The panel-toggle button's current clickable rect (physical px),
    /// set by `set_titlebar`.
    pub fn titlebar_toggle_rect(&self) -> (f32, f32, f32, f32) {
        self.titlebar_toggle
    }

    /// Rebuild the titlebar strip. `height` is the strip height,
    /// `toggle_x` the button's left edge (both physical px — the app
    /// clears the traffic lights with it).
    pub fn set_titlebar(&mut self, height: f32, toggle_x: f32) {
        let window_w = self.gpu.surface_config.width as f32;
        let mut instances = std::mem::take(&mut self.titlebar_instances);
        instances.clear();

        if height > 0.0 {
            let bg = self.ui.titlebar_bg;
            let rect = |x: f32, y: f32, w: f32, h: f32, c: Color| CellInstance {
                position: [x, y],
                size: [w, h],
                glyph_uv: [0.0, 0.0, 0.0, 0.0],
                fg_color: [c.r, c.g, c.b, c.a],
                bg_color: [c.r, c.g, c.b, c.a],
                shape: [0.0; 4],
            };
            instances.push(rect(0.0, 0.0, window_w, height, bg));
            // Hairline under the strip.
            instances.push(rect(0.0, height - 1.0, window_w, 1.0, self.ui.divider));

            // Panel-toggle icon, vertically centered: a small window
            // outline with its left pane filled. Sized in points, so
            // it is the same size next to the traffic lights on any
            // screen.
            let (gw, gh) = (self.pt(16.0).round(), self.pt(12.0).round());
            let pad = self.pt(6.0).round();
            let line = self.pt(1.25);
            let gx = (toggle_x + pad).round();
            let gy = ((height - gh) * 0.5).round();
            let ink = self.ui.tab_text;
            instances.push(kit::outlined(
                Rect::new(gx, gy, gw, gh),
                self.pt(2.5),
                line,
                bg,
                ink,
            ));
            instances.push(kit::fill(
                Rect::new(gx + line, gy + line, self.pt(4.0), gh - line * 2.0),
                ink,
            ));
            self.titlebar_toggle = (gx - pad, 0.0, gw + pad * 2.0, height);
        } else {
            self.titlebar_toggle = (0.0, 0.0, 0.0, 0.0);
        }

        self.titlebar_instances = instances;
        self.rebuild_combined_buffer();
    }
}
