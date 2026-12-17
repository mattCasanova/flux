//! What on the sidebar the pointer is over: which row, and which
//! tab that row is.

use flux_renderer::SidebarHit;
use flux_types::num;

use super::super::App;

impl App {
    /// The sidebar entry under the pointer right now, if the pointer
    /// is over the window at all.
    pub(in crate::app) fn tab_under_pointer(&mut self) -> Option<usize> {
        if !self.mouse.in_window {
            return None;
        }
        let pointer = self.mouse.last_cursor_pos;
        self.tab_at_pixel(pointer.x, pointer.y)
    }

    /// Track which sidebar entry the pointer is over; redraws the panel
    /// when that changes (the hovered entry shows a close button).
    pub(in crate::app) fn set_sidebar_hover(&mut self, hovered: Option<usize>) {
        if self.sidebar.hover != hovered {
            self.sidebar.hover = hovered;
            self.update_sidebar();
            self.view.request_redraw();
        }
    }

    /// The tab whose close button is at this pixel, if any. Only the
    /// hovered entry of a fully open panel shows one, so only it can
    /// be hit.
    pub(in crate::app) fn tab_close_at_pixel(&mut self, x: f64, y: f64) -> Option<usize> {
        match self.sidebar_hit(x, y) {
            SidebarHit::Close(index) => Some(index),
            SidebarHit::Row(_) | SidebarHit::Nothing => None,
        }
    }

    /// True when this pixel is on the sidebar panel: a rail that is
    /// open, or on its way open, reaches over the panes and takes
    /// the mouse there. Whatever is on the panel — an entry or
    /// the blank below them — nothing under it gets the mouse.
    pub(in crate::app) fn on_sidebar(&self, x: f64, y: f64) -> bool {
        let width = f64::from(self.sidebar_reach_px(self.now()));
        x >= 0.0 && x < width && y >= f64::from(self.view.titlebar_height_px())
    }

    /// [`Self::on_sidebar`] for where the pointer is, if it is over
    /// the window at all.
    pub(in crate::app) fn pointer_on_sidebar(&self) -> bool {
        let at = self.mouse.last_cursor_pos;
        self.mouse.in_window && self.on_sidebar(at.x, at.y)
    }

    /// Which sidebar entry a click lands on, if inside the panel.
    pub(in crate::app) fn tab_at_pixel(&mut self, x: f64, y: f64) -> Option<usize> {
        match self.sidebar_hit(x, y) {
            SidebarHit::Row(index) | SidebarHit::Close(index) => Some(index),
            SidebarHit::Nothing => None,
        }
    }

    /// What of the sidebar's rows this pixel is over: nothing when it
    /// is off the panel. The rows are first brought up to date (which
    /// draws nothing when nothing changed), so no press or hover meets
    /// the rows of a tab that has gone, or of a panel that has moved,
    /// since they were last drawn.
    fn sidebar_hit(&mut self, x: f64, y: f64) -> SidebarHit {
        if !self.on_sidebar(x, y) {
            return SidebarHit::Nothing;
        }
        self.update_sidebar();
        let Some(renderer) = &self.view.renderer else {
            return SidebarHit::Nothing;
        };
        renderer.sidebar_hit(num::f32_from_f64(x), num::f32_from_f64(y))
    }
}
