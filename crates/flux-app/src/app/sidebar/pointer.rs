//! What on the sidebar the pointer is over: which row, and which
//! tab that row is.

use flux_renderer::SidebarHit;
use flux_types::num;

use super::super::App;
use super::{RowOf, drawn_panel};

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
            SidebarHit::Close(row) => self.tab_in_row(row),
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
            SidebarHit::Row(row) | SidebarHit::Close(row) => self.tab_in_row(row),
            SidebarHit::Nothing => None,
        }
    }

    /// What of the sidebar's rows this pixel is over: nothing when it
    /// is off the panel. Two things are first held to now, from memory
    /// alone: what the rows stand for, against the tabs; and the
    /// panel's width and how far its words show, which move on by
    /// themselves while a rail opens or closes (a close button is
    /// drawn only once it is open). Only where one differs are the
    /// rows brought up to date: so no press or hover meets the row of
    /// a tab that has gone or moved, or misses a close button there
    /// now, and a pointer that only moves redraws nothing. (A panel
    /// that moves, or takes a new size or scale, is drawn again at
    /// once.)
    fn sidebar_hit(&mut self, x: f64, y: f64) -> SidebarHit {
        if !self.on_sidebar(x, y) {
            return SidebarHit::Nothing;
        }
        let now = self.now();
        let panel = drawn_panel(self.sidebar_drawn_px(now), self.sidebar.rail_open(now));
        let drawn = self.sidebar.last_drawn.as_ref();
        let drawn = drawn.map(|(_, _, _, width, _, shown, _)| (*width, *shown));
        if drawn != Some(panel) || !self.rows_now().eq(self.sidebar.row_of.iter().copied()) {
            self.update_sidebar();
        }
        let Some(renderer) = &self.view.renderer else {
            return SidebarHit::Nothing;
        };
        renderer.sidebar_hit(num::f32_from_f64(x), num::f32_from_f64(y))
    }

    /// The tab that row `row` stands for, by its place among the tabs
    /// now: the one place a row becomes a tab. Asked only after
    /// [`Self::sidebar_hit`] has held the rows to the tabs, so a row
    /// that stands for nothing, or for a tab that has gone, is a bug.
    fn tab_in_row(&self, row: usize) -> Option<usize> {
        let Some(of) = self.sidebar.row_of.get(row) else {
            log::error!(
                "sidebar row {row} was hit, but {} rows are kept: no tab",
                self.sidebar.row_of.len()
            );
            return None;
        };
        match *of {
            RowOf::Tab(id) => {
                let index = self.term.mux.tabs.iter().position(|tab| tab.id == id);
                if index.is_none() {
                    log::error!("sidebar row {row} stands for tab {id}, which has gone: no tab");
                }
                index
            }
        }
    }
}
