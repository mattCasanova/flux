//! The row chosen in the menu, moved by the keys: down and up, which
//! stop at the ends, and Tab and Shift+Tab, which wrap around.

use super::Autocomplete;

impl Autocomplete {
    /// Index of the chosen row among `visible_candidates`, from 0.
    #[must_use]
    pub const fn selected_index(&self) -> usize {
        self.selected
    }

    /// Move the choice down a row. Stops at the last.
    pub const fn select_next(&mut self) {
        if !self.active {
            return;
        }
        let max = self.visible.len();
        if self.selected + 1 < max {
            self.selected += 1;
        }
    }

    /// Move the choice up a row. Stops at the first.
    pub const fn select_prev(&mut self) {
        if !self.active {
            return;
        }
        self.selected = self.selected.saturating_sub(1);
    }

    /// Advance with wrap-around — Tab-cycling through the menu.
    pub const fn cycle_next(&mut self) {
        if !self.active {
            return;
        }
        let max = self.visible.len();
        if max > 0 {
            self.selected = (self.selected + 1) % max;
        }
    }

    /// Step backwards with wrap-around — Shift+Tab.
    pub const fn cycle_prev(&mut self) {
        if !self.active {
            return;
        }
        let max = self.visible.len();
        if max > 0 {
            self.selected = (self.selected + max - 1) % max;
        }
    }

    /// Stand on the candidate at `index` of those shown. False if
    /// there is none there.
    pub const fn select(&mut self, index: usize) -> bool {
        if !self.active || index >= self.visible.len() {
            return false;
        }
        self.selected = index;
        true
    }
}
