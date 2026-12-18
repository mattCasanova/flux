//! The sidebar's right edge: taking hold of it and dragging it to a
//! new width.

use flux_types::num;
use flux_types::{Button, Press};

use super::super::App;
use super::super::mouse::Drag;

/// How far either side of the sidebar's edge, in points, a press
/// still takes hold of it.
const SIDEBAR_EDGE_REACH_PT: f32 = 3.0;

impl App {
    // ---- dragging the sidebar's edge ----

    /// Is (`x`, `y`) on the sidebar's right edge, where a drag makes
    /// it wider or narrower? Only the full panel has such an edge:
    /// the rail is as wide as its icons.
    pub(in crate::app) fn on_sidebar_edge(&self, x: f64, y: f64) -> bool {
        if !self.sidebar.visible || self.sidebar.as_rail || self.overlays.modal_open() {
            return false;
        }
        let edge = f64::from(self.sidebar_width_px());
        let reach = f64::from(SIDEBAR_EDGE_REACH_PT * self.view.screen.scale);
        (x - edge).abs() <= reach && y >= f64::from(self.view.titlebar_height_px())
    }

    /// A press or release of the left button, for the sidebar's
    /// edge: a press on it starts a drag, and the release ends one,
    /// writing the new width to the config. True if the event was
    /// the edge's.
    pub(in crate::app) fn sidebar_edge_button(&mut self, state: Press, button: Button) -> bool {
        if button != Button::Left {
            return false;
        }
        let at = self.mouse.last_cursor_pos;
        match state {
            Press::Pressed if self.mouse.in_window && self.on_sidebar_edge(at.x, at.y) => {
                self.begin_drag(Drag::SidebarEdge {
                    began_at: self.prefs.config.sidebar.width,
                });
                true
            }
            Press::Released if self.mouse.sidebar_drag().is_some() => {
                self.end_sidebar_drag();
                true
            }
            // A press off the edge, and a release when no drag is
            // held, are not the edge's.
            Press::Pressed | Press::Released => false,
        }
    }

    /// Let go of the sidebar's edge, if it is held: the width it was
    /// dragged to is written to the config. Also for when the drag
    /// can no longer go on (the sidebar was hidden or made a rail,
    /// something opened over the window, the window lost the
    /// keyboard and with it, perhaps, the button's release).
    #[expect(
        clippy::float_cmp,
        reason = "asks whether the drag left the stored width as it found it; both are the same stored number or they are not"
    )]
    pub(crate) fn end_sidebar_drag(&mut self) {
        let Some(began_at) = self.mouse.let_go_of_edge() else {
            return;
        };
        let width = self.prefs.config.sidebar.width;
        if width != began_at {
            // Through the settings' own path: the window already has
            // the width; this writes it to the file.
            self.apply_setting(&crate::settings::Change {
                setting: crate::settings::Setting::SidebarWidth,
                value: crate::settings::Value::Float(f64::from(width)),
            });
        }
        self.show_pointer_shape();
    }

    /// The pointer moved while the sidebar's edge is held: the
    /// sidebar is as wide as where the pointer is, in whole points
    /// and within the widths the settings page allows. False, and
    /// the drag is over, if there is no longer an edge to hold.
    #[expect(
        clippy::float_cmp,
        reason = "the width is in whole points; this asks whether it is the one already stored"
    )]
    pub(in crate::app) fn drag_sidebar_edge(&mut self, x: f64) -> bool {
        if !self.sidebar.visible || self.sidebar.as_rail || self.overlays.modal_open() {
            self.end_sidebar_drag();
            return false;
        }
        let (least, most) = crate::settings::SIDEBAR_WIDTH_RANGE;
        let width = num::f32_from_f64(
            (x / f64::from(self.view.screen.scale))
                .round()
                .clamp(least, most),
        );
        if width != self.prefs.config.sidebar.width {
            self.prefs.config.sidebar.width = width;
            self.relayout_everything();
            self.view.request_redraw();
        }
        true
    }
}
