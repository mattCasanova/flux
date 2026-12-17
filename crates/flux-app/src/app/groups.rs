//! Tab groups: bringing one forward, starting one, and moving the tab
//! on screen to another. The groups themselves are the mux's; this is
//! what each change asks of the window.

use super::App;

impl App {
    /// Show the `n`th tab (from 0) of the group in front. Past the
    /// group's end it does nothing.
    pub(super) fn select_in_group(&mut self, n: usize) {
        self.leaving_settings();
        if self.term.mux.select_in_group(n) {
            self.after_tab_switch();
        }
    }

    /// Bring group `k` (from 0) forward: the tab last in front there
    /// comes back. A group already in front stays as it is.
    pub(super) fn select_group(&mut self, k: usize) {
        self.leaving_settings();
        if self.term.mux.select_group(k) {
            self.after_tab_switch();
        }
    }

    /// Bring the next (`step` 1) or previous (-1) group forward. False,
    /// with nothing done, when there is one group.
    pub(super) fn cycle_group(&mut self, step: i32) -> bool {
        self.leaving_settings();
        let moved = self.term.mux.cycle_group(step);
        if moved {
            self.after_tab_switch();
        }
        moved
    }

    /// Start a new group after the one in front, with a new tab in the
    /// focused pane's folder, and show it.
    pub(super) fn new_group(&mut self) {
        self.open_beside_focus("group", |mux, new| mux.create_group(new).map(|_| ()));
    }

    /// Move the tab on screen to the next (`step` 1) or previous (-1)
    /// group, whose box it then shows in. It stays on screen: its
    /// panes, its find bar and its layout are left as they are. The
    /// sidebar is drawn again, the row under the pointer looked for
    /// again (the rows moved under it), and the session is saved.
    /// False, with nothing done, when there is one group.
    pub(super) fn move_tab_to_group(&mut self, step: i32) -> bool {
        if !self.term.mux.move_tab(step) {
            return false;
        }
        self.update_sidebar();
        let under = self.row_under_pointer();
        self.set_sidebar_hover(under);
        self.view.request_redraw();
        let now = self.now();
        self.term.session_changed(now);
        true
    }
}
