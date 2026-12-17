//! What on the sidebar the pointer is over: which row, and which
//! tab or group that row is.

use flux_renderer::SidebarHit;
use flux_types::num;
use winit::dpi::PhysicalPosition;

use super::super::App;
use super::super::mouse::Pressed;
use super::groups::RowOf;
use super::{Hover, drawn_panel};

/// What a row of the sidebar is, as the tabs and groups stand now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowIs {
    /// A tab, by its place among the tabs.
    Tab(usize),
    /// A group, by its place among the groups.
    Group(usize),
}

impl App {
    /// The sidebar row under the pointer right now, if the pointer is
    /// over the window at all.
    fn row_under_pointer(&mut self) -> Option<usize> {
        if !self.mouse.in_window {
            return None;
        }
        let pointer = self.mouse.last_cursor_pos;
        self.row_at_pixel(pointer.x, pointer.y)
    }

    /// Hover the row under the pointer, worked out again: the rows may
    /// have moved under it, or it over them. What the pointer is
    /// offered (a row lit, its close button, its card) is what a press
    /// there would do. So it is offered nothing while a selection or a
    /// forwarded drag runs across the sidebar, while a modal overlay
    /// has the pointer, while a name is typed in a row (a press keeps
    /// it before it does anything), and where a press has just changed what lies
    /// under a pointer that has not moved since (the click guard): a
    /// press there does nothing. After a key, the row now under the
    /// pointer is offered at once: a key is never the first click of
    /// a double-click.
    pub(in crate::app) fn hover_under_pointer(&mut self) {
        let offers_nothing = self.mouse.in_a_drag()
            || self.overlays.modal_open()
            || self.sidebar.is_naming()
            || self.pointer_is_on_click_guard();
        let hover = if offers_nothing || !self.mouse.in_window {
            None
        } else {
            let at = self.mouse.last_cursor_pos;
            match self.sidebar_hit(at.x, at.y) {
                SidebarHit::Row(row) | SidebarHit::Close(row) => Some(Hover::Row(row)),
                SidebarHit::Plus => Some(Hover::Plus),
                SidebarHit::Nothing => None,
            }
        };
        self.set_sidebar_pointer(hover);
    }

    /// Track which sidebar row the pointer is over; redraws the panel
    /// when that changes (a hovered tab's row shows a close button).
    pub(in crate::app) fn set_sidebar_hover(&mut self, hovered: Option<usize>) {
        self.set_sidebar_pointer(hovered.map(Hover::Row));
    }

    /// Track what of the sidebar the pointer is over: a row, the plus
    /// or neither. Redraws the panel when that changes: a hovered
    /// tab's row shows a close button, and the plus under the pointer
    /// is lit.
    fn set_sidebar_pointer(&mut self, hover: Option<Hover>) {
        if self.sidebar.hover != hover {
            self.sidebar.hover = hover;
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

    /// Whether this pixel is on the plus over the rows.
    pub(in crate::app) fn plus_at_pixel(&mut self, x: f64, y: f64) -> bool {
        self.sidebar_hit(x, y) == SidebarHit::Plus
    }

    /// Which sidebar row this pixel is over, if inside the panel.
    pub(in crate::app) fn row_at_pixel(&mut self, x: f64, y: f64) -> Option<usize> {
        match self.sidebar_hit(x, y) {
            SidebarHit::Row(row) | SidebarHit::Close(row) => Some(row),
            SidebarHit::Plus | SidebarHit::Nothing => None,
        }
    }

    /// A press on the sidebar panel at `pos`. On the plus it opens
    /// the plus's menu; on a tab's close button it closes the tab;
    /// elsewhere on a row it does what [`Self::press_row`] says; on the
    /// blank below the rows, nothing. (Where the pointer is guarded no
    /// press comes here: `App::on_mouse_button` takes it first.) And
    /// where it leaves under the still pointer something it did not
    /// expect, it guards the pointer (see [`Self::meets_what_it_did`]):
    /// a group brought forward puts another row there, and the second
    /// click of a double-click must not land on it.
    pub(in crate::app) fn press_on_sidebar(&mut self, pos: PhysicalPosition<f64>) {
        if self.plus_at_pixel(pos.x, pos.y) {
            self.open_plus_menu();
            // The menu now hangs under the pointer: the second click
            // of a double-click must pick nothing from it. (A second
            // press on the plus still closes it: that is asked before
            // the guard.)
            return self.guard_pointer();
        }
        // Held to the tabs first, so the rows kept are the rows now.
        let Some(row) = self.row_at_pixel(pos.x, pos.y) else {
            return;
        };
        let before = self.sidebar.row_of.clone();
        self.count_click_on_row(pos, row);
        // The close button comes before a double-click: two presses
        // on it are two closes.
        if let Some(index) = self.tab_close_at_pixel(pos.x, pos.y) {
            self.close_tab_at(index);
        } else if self.mouse.second_click() {
            self.name_row(row);
        } else {
            self.press_row(row);
        }
        if !self.meets_what_it_did(&before, row) {
            self.guard_pointer();
            self.hover_under_pointer();
        }
    }

    /// Whether the pointer, still on row `row`, meets after a press
    /// what it met before (`before`, the rows then): the same thing,
    /// or, where the press closed that tab, the row that was below
    /// it, slid up into its place. That one is expected: closing
    /// several tabs in a row is a press on each in turn, as in a
    /// browser.
    fn meets_what_it_did(&mut self, before: &[RowOf], row: usize) -> bool {
        let tabs = &self.term.mux.tabs;
        let kept = |of: &&RowOf| match of {
            RowOf::Tab(id) => tabs.iter().any(|tab| tab.id == *id),
            RowOf::Group(_) => true,
        };
        let expected = before.iter().filter(kept).nth(row).copied();
        let under = self.row_under_pointer();
        under.and_then(|at| self.sidebar.row_of.get(at).copied()) == expected
    }

    /// Note a press at `pos` on row `row`, by what the row stands for:
    /// a press on another row begins a run of clicks of its own.
    fn count_click_on_row(&mut self, pos: PhysicalPosition<f64>, row: usize) {
        let Some(of) = self.sidebar.row_of.get(row).copied() else {
            // `row_is` says so when the press is acted on.
            return;
        };
        let pressed = match of {
            RowOf::Tab(id) => Pressed::TabRow(id),
            RowOf::Group(k) => Pressed::GroupRow(k),
        };
        let now = self.now();
        self.mouse.count_click(pos, now, pressed);
    }

    /// The second press of a double-click on row `row`: name the tab
    /// or the group it stands for. A page's row has no name to give.
    fn name_row(&mut self, row: usize) {
        // When it is neither, `row_is` has said why.
        let Some(is) = self.row_is(row) else { return };
        match is {
            RowIs::Tab(index) => self.name_tab_at(index),
            RowIs::Group(k) => self.name_group_at(k),
        }
    }

    /// A press on row `row`, off its close button: a tab's row shows
    /// the tab, and a group's row brings the group forward, at the tab
    /// last in front there. The open group's row does that only from
    /// the settings page, as the group's key does; with one of its
    /// tabs on screen it is in front already, and nothing happens.
    fn press_row(&mut self, row: usize) {
        // When it is neither, `row_is` has said why.
        let Some(is) = self.row_is(row) else { return };
        match is {
            RowIs::Tab(index) => self.select_tab(index),
            RowIs::Group(k)
                if self.term.mux.open_group() == Some(k) && !self.term.settings_shown() => {}
            RowIs::Group(k) => {
                self.select_group(k);
                // A group brought forward is a click of its own: one
                // double-click never brings a group forward and names
                // it, where its row stays put and no guard is set.
                self.mouse.end_the_run();
            }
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
        let drawn = drawn.map(|(_, _, _, width, _, shown, ..)| (*width, *shown));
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
