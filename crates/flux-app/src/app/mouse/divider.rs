//! Dragging the divider between two split panes, to give one more
//! room and the other less.

use flux_mux::{Divider, DividerMove, PaneFloor, SplitAxis};
use flux_types::{Point, num};
use winit::dpi::PhysicalPosition;
use winit::window::CursorIcon;

use super::super::App;
use super::Drag;

/// The fewest columns a drag leaves a pane.
const LEAST_PANE_COLS: usize = 20;
/// The fewest rows of output a drag leaves a pane, over its input box
/// at one line.
const LEAST_OUTPUT_ROWS: usize = 2;

/// The pointer's shape on a divider of a split along `axis`.
pub(super) const fn pointer_for(axis: SplitAxis) -> CursorIcon {
    match axis {
        SplitAxis::Horizontal => CursorIcon::ColResize,
        SplitAxis::Vertical => CursorIcon::RowResize,
    }
}

impl super::MouseState {
    /// The divider held, while one is.
    pub(in crate::app) const fn divider_drag(&self) -> Option<Divider> {
        match self.drag {
            Drag::Divider(held) => Some(held),
            Drag::None | Drag::Selecting | Drag::Forwarding | Drag::SidebarEdge { .. } => None,
        }
    }
}

impl App {
    /// The divider a press where the pointer is would take hold of.
    /// None off the window, under a modal overlay, where the pointer
    /// is guarded, on the sidebar or its edge, and on the completion
    /// menu or the history panel. The press and the pointer's shape
    /// both ask this, so the shape never offers what a press would
    /// not do.
    fn divider_under_pointer(&self) -> Option<Divider> {
        let at = self.mouse.last_cursor_pos;
        let covered = !self.mouse.in_window
            || self.overlays.modal_open()
            || self.pointer_is_on_click_guard()
            || self.on_sidebar(at.x, at.y)
            || self.on_sidebar_edge(at.x, at.y)
            || self.on_menu_or_history(num::f32_from_f64(at.x), num::f32_from_f64(at.y));
        if covered {
            return None;
        }
        self.term.mux.focused_tab()?.divider_at(point(at))
    }

    /// A left press: on a divider, take hold of it. True if taken.
    /// The focus, the count of clicks, a selection and the click
    /// guard are left as they were.
    pub(super) fn press_on_divider(&mut self) -> bool {
        let Some(divider) = self.divider_under_pointer() else {
            return false;
        };
        self.begin_drag(Drag::Divider(divider));
        // A key may have changed what lies under a still pointer and
        // left it drawn as the arrow.
        self.show_pointer_shape();
        true
    }

    /// The pointer moved to `at` while `held` is held. If the drag
    /// can no longer go on, it is cut short.
    pub(in crate::app) fn drag_divider(&mut self, held: Divider, at: PhysicalPosition<f64>) {
        if self.overlays.modal_open() {
            return self.cut_divider_drag_short();
        }
        let Some(renderer) = &self.view.renderer else {
            log::error!("a divider is held with no renderer to give a cell's size; the drag ends");
            return self.cut_divider_drag_short();
        };
        let cell = renderer.cell_metrics();
        // Half a cell of slack: the ratio is kept as a share, and the
        // share times the room can come back a hair under 20 cells,
        // which the layout would round down to 19.
        let floor = PaneFloor {
            width: (num::f32_from_usize(LEAST_PANE_COLS) + 0.5) * cell.width,
            height: renderer.input_bar_measure().height(1)
                + (num::f32_from_usize(LEAST_OUTPUT_ROWS) + 0.5) * cell.height,
        };
        let Some(tab) = self.term.mux.focused_tab_mut() else {
            log::error!("a divider is held with no tab in front; the drag ends");
            return self.cut_divider_drag_short();
        };
        match tab.move_divider(held, point(at), floor) {
            DividerMove::Moved => {
                // The model laid its tab out to place the panes; this
                // lays it out again from the window, and tells each
                // shell whose columns or rows changed.
                self.relayout_everything();
                self.view.request_redraw();
                let now = self.now();
                self.term.session_changed(now);
            }
            // Where it was, at a limit or moved across its axis alone:
            // nothing to tell.
            DividerMove::Stayed => {}
            DividerMove::Gone => self.cut_divider_drag_short(),
        }
    }

    /// The left button came up. True if a divider was held.
    pub(in crate::app) fn divider_released(&mut self) -> bool {
        if self.mouse.divider_drag().is_none() {
            return false;
        }
        self.end_divider_drag();
        // Free again, the pointer may be on a row of the sidebar or
        // on the rail.
        self.hover_under_pointer();
        self.aim_rail();
        true
    }

    /// Let go of the divider, if one is held.
    fn end_divider_drag(&mut self) {
        if self.mouse.divider_drag().is_some() {
            self.mouse.drag = Drag::None;
            self.show_pointer_shape();
        }
    }

    /// The drag can no longer go on, and the button is still down:
    /// let go of the divider, if one is held, and eat the release to
    /// come, so that it is not a click on what lies under it.
    pub(super) fn cut_divider_drag_short(&mut self) {
        if self.mouse.divider_drag().is_some() {
            self.mouse.swallow_release = true;
            self.end_divider_drag();
        }
    }

    /// The axis of the divider held; else, with no drag held, of the
    /// one under the pointer.
    pub(super) fn divider_pointer(&self) -> Option<SplitAxis> {
        match self.mouse.drag() {
            Drag::Divider(held) => Some(held.axis()),
            Drag::None => self.divider_under_pointer().as_ref().map(Divider::axis),
            Drag::Selecting | Drag::Forwarding | Drag::SidebarEdge { .. } => None,
        }
    }
}

/// The pointer's place as the model reads it.
const fn point(at: PhysicalPosition<f64>) -> Point {
    Point::new(num::f32_from_f64(at.x), num::f32_from_f64(at.y))
}
