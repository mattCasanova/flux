//! The timers: whatever has come due, and when to wake next.

use super::{App, CURSOR_BLINK, SWEEP_FRAME};

impl App {
    /// Do whatever has come due by `now` — a sidebar refresh, a
    /// notice whose time is up, a save of the session — and return
    /// when to wake next, if anything is still pending.
    pub(crate) fn run_timers(&mut self, now: std::time::Instant) -> Option<std::time::Instant> {
        if self.sidebar_wakeup.is_some_and(|at| now >= at) {
            self.sidebar_wakeup = None;
            self.update_sidebar();
            self.request_redraw();
        }
        // The rail on its way open or closed: draw where it has got
        // to. So too a working tab's sliding bar.
        let rail_moving = self.rail.moving(now);
        if rail_moving || self.rail_was_moving {
            self.rail_was_moving = rail_moving;
            self.update_sidebar_at(now);
            self.request_redraw();
        } else if self.sweeping && !self.window_hidden {
            // Only the bar has moved: the entries are as they were,
            // and nothing is asked of the disk or the system to draw
            // the next frame of it.
            self.advance_sweep(now);
        }
        self.poll_config(now);
        self.next_waiting_flash(now);
        // Compared, not scheduled: a wake-up that arrives a moment
        // early or is overtaken by another event cannot leave a
        // lapsed notice on screen.
        if self.sync_notice(now) {
            self.request_redraw();
        }
        if self.session_save_due.is_some_and(|at| now >= at) {
            self.save_session();
        }
        if self.cursor_turns_at.is_some_and(|at| now >= at) {
            self.cursor_turns_at = Some(now + CURSOR_BLINK);
            // Nothing is redrawn for a cursor that is not on screen:
            // behind an overlay, or with the settings page in front.
            // It waits shown, to be there when it is uncovered.
            let covered = self.overlay_open() || self.settings_shown();
            let on = covered || !self.cursor_on;
            if on != self.cursor_on {
                self.cursor_on = on;
                self.show_cursor_phase();
            }
        }
        self.sidebar_wakeup = self
            .mux
            .tabs
            .iter()
            .flat_map(|tab| tab.root.panes())
            .filter_map(|pane| pane.next_sidebar_change(now))
            .min();
        [
            rail_moving.then(|| now + crate::rail::FRAME),
            // A window nobody can see owes no frames.
            (self.sweeping && !self.window_hidden).then(|| now + SWEEP_FRAME),
            self.sidebar_wakeup,
            self.notice_deadline(now),
            self.session_save_due,
            self.cursor_turns_at,
            self.watch.as_ref().map(|watch| watch.due),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}
