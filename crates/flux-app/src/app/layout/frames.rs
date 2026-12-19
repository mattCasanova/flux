//! The lines round the panes, as the layout hands them to the scene.

use super::super::App;
use flux_types::num;

impl App {
    /// Hand the renderer the dividers and the focused border, and
    /// keep that for the next scene. With no renderer, nothing is
    /// kept, so a later draw does not take the lines down.
    pub(super) fn update_pane_frames(&mut self) {
        let (gutters, focused, bounds) = match self.term.mux.focused_tab() {
            Some(tab) => (tab.dividers(), super::focus_frame(tab), tab.content()),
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
        let strip = flux_types::FrameStrip {
            gutters,
            focused,
            room: bounds,
            outer,
        };
        let Some(renderer) = &mut self.view.renderer else {
            return;
        };
        renderer.set_pane_frames(&strip.gutters, strip.focused, strip.room, strip.outer);
        self.frames_drawn = Some(strip);
    }
}
