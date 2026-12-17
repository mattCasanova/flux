//! The click guard. Where a press has just changed what lies under a
//! pointer that did not move, the pointer offers nothing there until
//! it moves: a press there picks nothing, and nothing there is
//! hovered. The second click of a double-click must not land on what
//! the first put under it.

use super::super::App;

/// How far, in points, the pointer may drift between the two clicks
/// of a double-click and still count as not having moved.
const CLICK_GUARD_PT: f32 = 4.0;

impl App {
    /// Guard the pointer where it is: a press just changed what lies
    /// under it.
    pub(in crate::app) const fn guard_pointer(&mut self) {
        self.mouse.click_guard = Some(self.mouse.last_cursor_pos);
    }

    /// The pointer has not moved from where it was guarded (give or
    /// take a hand's tremor).
    pub(in crate::app) fn pointer_is_on_click_guard(&self) -> bool {
        self.mouse.click_guard.is_some_and(|guard| {
            let at = self.mouse.last_cursor_pos;
            let slack = f64::from(CLICK_GUARD_PT * self.view.screen.scale);
            (at.x - guard.x).abs() <= slack && (at.y - guard.y).abs() <= slack
        })
    }

    /// The pointer moved: away from where it was guarded, the guard
    /// is done with.
    pub(in crate::app) fn drop_click_guard_once_away(&mut self) {
        if !self.pointer_is_on_click_guard() {
            self.mouse.click_guard = None;
        }
    }
}
