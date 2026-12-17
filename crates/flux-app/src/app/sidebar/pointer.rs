//! What on the sidebar the pointer is over: which row, and which
//! tab or group that row is.

use flux_renderer::SidebarHit;
use flux_types::num;

use super::super::App;
use super::drawn_panel;
use super::groups::RowOf;

/// What a row of the sidebar is, as the tabs and groups stand now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum RowIs {
    /// A tab, by its place among the tabs.
    Tab(usize),
    /// A group, by its place among the groups.
    Group(usize),
}

impl App {
    /// The sidebar row under the pointer right now, if the pointer is
    /// over the window at all.
    pub(in crate::app) fn row_under_pointer(&mut self) -> Option<usize> {
        if !self.mouse.in_window {
            return None;
        }
        let pointer = self.mouse.last_cursor_pos;
        self.row_at_pixel(pointer.x, pointer.y)
    }

    /// The row the pointer hovers now: the one under it, but none
    /// while a selection or a forwarded drag runs across the sidebar.
    pub(in crate::app) fn row_to_hover(&mut self) -> Option<usize> {
        if self.mouse.dragging() {
            None
        } else {
            self.row_under_pointer()
        }
    }

    /// Track which sidebar row the pointer is over; redraws the panel
    /// when that changes (a hovered tab's row shows a close button).
    pub(in crate::app) fn set_sidebar_hover(&mut self, hovered: Option<usize>) {
        if self.sidebar.hover != hovered {
            self.sidebar.hover = hovered;
            self.update_sidebar();
            self.view.request_redraw();
        }
    }

    /// The tab whose close button is at this pixel, if any. Only the
    /// hovered tab's row of a fully open panel shows one, so only it
    /// can be hit.
    pub(in crate::app) fn tab_close_at_pixel(&mut self, x: f64, y: f64) -> Option<usize> {
        let SidebarHit::Close(row) = self.sidebar_hit(x, y) else {
            return None;
        };
        match self.row_is(row)? {
            RowIs::Tab(index) => Some(index),
            RowIs::Group(k) => {
                log::error!(
                    "the close button of row {row} was hit, and that row is group {k}'s, which has none"
                );
                None
            }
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

    /// Which sidebar row this pixel is over, if inside the panel.
    pub(in crate::app) fn row_at_pixel(&mut self, x: f64, y: f64) -> Option<usize> {
        match self.sidebar_hit(x, y) {
            SidebarHit::Row(row) | SidebarHit::Close(row) => Some(row),
            SidebarHit::Nothing => None,
        }
    }

    /// A press on row `row`, off its close button: a tab's row shows
    /// the tab, and a group's row brings the group forward, at the tab
    /// last in front there. The open group's row does that only from
    /// the settings page, as the group's key does; with one of its
    /// tabs on screen it is in front already, and nothing happens.
    pub(in crate::app) fn press_row(&mut self, row: usize) {
        // When it is neither, `row_is` has said why.
        let Some(is) = self.row_is(row) else { return };
        match is {
            RowIs::Tab(index) => self.select_tab(index),
            RowIs::Group(k)
                if self.term.mux.open_group() == Some(k) && !self.term.settings_shown() => {}
            RowIs::Group(k) => self.select_group(k),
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
        if drawn != Some(panel) || self.rows_now() != self.sidebar.row_of {
            self.update_sidebar();
        }
        let Some(renderer) = &self.view.renderer else {
            return SidebarHit::Nothing;
        };
        renderer.sidebar_hit(num::f32_from_f64(x), num::f32_from_f64(y))
    }

    /// What row `row` is now: the tab it stands for, by its place
    /// among the tabs, or the group, by its place among the groups.
    /// The one place a row becomes a tab or a group. Asked only after
    /// [`Self::sidebar_hit`] has held the rows to the tabs and groups,
    /// so a row that stands for nothing, or for a tab or group that
    /// has gone, is a bug.
    fn row_is(&self, row: usize) -> Option<RowIs> {
        let Some(of) = self.sidebar.row_of.get(row) else {
            log::error!(
                "sidebar row {row} was hit, but {} rows are kept: nothing",
                self.sidebar.row_of.len()
            );
            return None;
        };
        let is = match *of {
            RowOf::Tab(id) => {
                let index = self.term.mux.tabs.iter().position(|tab| tab.id == id);
                index.map(RowIs::Tab)
            }
            RowOf::Group(k) => (k < self.term.mux.groups().len()).then_some(RowIs::Group(k)),
        };
        if is.is_none() {
            log::error!("sidebar row {row} stands for {of:?}, which has gone: nothing");
        }
        is
    }
}

#[cfg(test)]
impl App {
    /// For tests: the tab whose row is at this pixel; `None` off the
    /// rows, and on a group's row.
    pub(in crate::app) fn tab_at_pixel(&mut self, x: f64, y: f64) -> Option<usize> {
        let row = self.row_at_pixel(x, y)?;
        match self.row_is(row)? {
            RowIs::Tab(index) => Some(index),
            RowIs::Group(_) => None,
        }
    }
}
