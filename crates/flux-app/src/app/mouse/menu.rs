//! The wheel over the completion menu: it scrolls the menu's list,
//! and not the pane the menu lies over.

use flux_types::num;
use winit::event::MouseScrollDelta;

use super::super::{App, PopupState};

impl App {
    /// Scroll the completion menu's list if it is up and the pointer
    /// is on it or on its card. False if the wheel is not the
    /// menu's; true even when the list has nowhere further to go, so
    /// that what is under the menu does not scroll instead.
    pub(in crate::app) fn handle_menu_wheel(&mut self, delta: MouseScrollDelta) -> bool {
        if !matches!(self.overlays.popup, PopupState::Autocomplete) || !self.mouse.in_window {
            return false;
        }
        let Some(renderer) = &self.view.renderer else {
            return false;
        };
        let at = self.mouse.last_cursor_pos;
        let (x, y) = (num::f32_from_f64(at.x), num::f32_from_f64(at.y));
        let inside = |rect: flux_types::Rect| {
            x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
        };
        let on_menu = renderer.autocomplete_rect().is_some_and(inside)
            || renderer.autocomplete_detail_rect().is_some_and(inside);
        let Some((_, row_h, rows)) = renderer.autocomplete_rows().filter(|_| on_menu) else {
            return false;
        };
        // One swipe on a trackpad is dozens of small moves: the list
        // goes by rows travelled, not by events received.
        self.mouse.scroll_accum += match delta {
            MouseScrollDelta::LineDelta(_, lines) => lines,
            MouseScrollDelta::PixelDelta(by) => num::f32_from_f64(by.y) / row_h,
        };
        let whole = self.mouse.scroll_accum.trunc();
        if whole != 0.0 {
            self.mouse.scroll_accum -= whole;
            // Wheel up (positive) shows earlier entries.
            self.scroll_menu(-num::i32_from_f32(whole), rows);
        }
        true
    }

    /// Move the menu's list `by` entries, `rows` of them being
    /// drawn, no further than its ends. The choice stays where it is
    /// while it is still drawn, and otherwise goes to the nearest
    /// entry that is.
    fn scroll_menu(&mut self, by: i32, rows: usize) {
        let entries = self.typing.autocomplete.visible_len();
        let last_first = entries.saturating_sub(rows);
        let first = crate::palette::moved(self.typing.menu_first, by, last_first);
        let stood_on = self
            .typing
            .autocomplete
            .selected_index()
            .clamp(first, first + rows.saturating_sub(1));
        if !self.typing.autocomplete.select(stood_on) {
            log::error!(
                "the completion menu was scrolled to entry {stood_on} of {entries}, which it does not have"
            );
            return;
        }
        self.typing.menu_first = first;
        self.update_input_display();
        self.view.request_redraw();
    }
}
