//! The click guard. It is for the second click of a double-click:
//! where a press has just changed what lies under a pointer that did
//! not move, that click must not land on what the first put there.
//!
//! So the pointer offers nothing there: a left press picks nothing, on
//! a row of an overlay, of the sidebar or in a pane, and nothing is
//! hovered.
//!
//! It lasts as long as a double-click may ([`MULTI_CLICK_WINDOW`],
//! from the press that set it, by the app's clock), and ends sooner
//! if the pointer moves away. After that a press there is a new click.
//! A guarded press neither spends the guard nor sets it again: the
//! third click of a triple-click is dead only if it too comes within
//! that one window from the press that set the guard.

use winit::event::{ElementState, MouseButton};

use super::super::App;
use super::MULTI_CLICK_WINDOW;
use super::press::MULTI_CLICK_DIST_PX;

/// How far, in points, the pointer may drift between the two clicks
/// of a double-click and still count as not having moved. Never less
/// than the pixels a double-click may drift ([`MULTI_CLICK_DIST_PX`]):
/// at 1x four points are fewer.
const CLICK_GUARD_PT: f32 = 4.0;

impl App {
    /// Guard the pointer where it is, from now: a press just changed
    /// what lies under it.
    pub(in crate::app) fn guard_pointer(&mut self) {
        self.mouse.click_guard = Some((self.now(), self.mouse.last_cursor_pos));
    }

    /// The pointer is guarded now: its guard is younger than a
    /// double-click, and the pointer has not moved from where it was
    /// set (give or take a hand's tremor). The one answer every asker
    /// takes: the presses, an overlay's rows and the hover.
    pub(in crate::app) fn pointer_is_on_click_guard(&self) -> bool {
        self.mouse.click_guard.is_some_and(|(set, guard)| {
            let young = self.now().saturating_duration_since(set) < MULTI_CLICK_WINDOW;
            let at = self.mouse.last_cursor_pos;
            let points = f64::from(CLICK_GUARD_PT * self.view.screen.scale);
            let slack = points.max(MULTI_CLICK_DIST_PX);
            young && (at.x - guard.x).abs() <= slack && (at.y - guard.y).abs() <= slack
        })
    }

    /// A left press where the pointer is guarded does nothing, on the
    /// sidebar (its edge and its rows), the settings page or a pane,
    /// and its release goes no further. True when the press was taken.
    /// Asked once, in `App::on_mouse_button`, after an open overlay
    /// has had the press: there a press outside still closes it, and
    /// only its rows ask the guard.
    pub(in crate::app) fn press_on_click_guard(
        &mut self,
        state: ElementState,
        button: MouseButton,
    ) -> bool {
        let taken = state == ElementState::Pressed
            && button == MouseButton::Left
            && self.pointer_is_on_click_guard();
        if taken {
            self.mouse.swallow_release = true;
        }
        taken
    }

    /// The pointer moved: away from where it was guarded, or after the
    /// guard has aged, the guard is done with.
    pub(in crate::app) fn drop_click_guard_once_away(&mut self) {
        if !self.pointer_is_on_click_guard() {
            self.mouse.click_guard = None;
        }
    }
}
