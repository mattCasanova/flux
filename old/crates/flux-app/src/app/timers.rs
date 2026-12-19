//! The timers: whatever has come due, and when to wake next.

use super::{App, CURSOR_BLINK, SWEEP_FRAME};

impl App {
    /// Do whatever has come due by `now` — a sidebar refresh, a
    /// notice whose time is up, a save of the session, a program's
    /// clipboard write that waited, the text an accessibility client
    /// reads — and return
    /// when to wake next, if anything is still pending.
    pub(crate) fn run_timers(&mut self, now: std::time::Instant) -> Option<std::time::Instant> {
        self.sweep_surfaces();
        if self.sidebar.wakeup.is_some_and(|at| now >= at) {
            self.sidebar.wakeup = None;
            self.update_sidebar();
            self.view.request_redraw();
        }
        // The rail on its way open or closed: draw where it has got
        // to. So too a working tab's sliding bar.
        let rail_moving = self.sidebar.rail.moving(now);
        if rail_moving || self.sidebar.rail_was_moving {
            self.sidebar.rail_was_moving = rail_moving;
            self.update_sidebar_at(now);
            self.view.request_redraw();
        } else if self.sidebar.sweep.sliding && !self.view.window_hidden {
            // Only the bar has moved: the entries are as they were,
            // and nothing is asked of the disk or the system to draw
            // the next frame of it.
            self.advance_sweep(now);
        }
        self.poll_config(now);
        self.notices.next_in_turn(now);
        // Compared, not scheduled: a wake-up that arrives a moment
        // early or is overtaken by another event cannot leave a
        // lapsed notice on screen.
        if self.sync_notice(now) {
            self.view.request_redraw();
        }
        if self.term.session_save_due.is_some_and(|at| now >= at) {
            self.save_session();
        }
        if self.view.cursor_turns_at.is_some_and(|at| now >= at) {
            self.view.cursor_turns_at = Some(now + CURSOR_BLINK);
            // Nothing is redrawn for a cursor that is not on screen:
            // behind an overlay, or with the settings page in front.
            // It waits shown, to be there when it is uncovered.
            let covered = self.overlays.modal_open() || self.term.settings_shown();
            let on = covered || !self.view.cursor_on;
            if on != self.view.cursor_on {
                self.view.cursor_on = on;
                self.show_cursor_phase();
            }
        }
        let clipboard_due = self.carry_out_clipboard_writes(now);
        let access_due = self.push_access(now);
        self.sidebar.wakeup = self
            .term
            .mux
            .tabs
            .iter()
            .flat_map(|tab| tab.root.panes())
            .filter_map(|pane| pane.next_sidebar_change(now))
            .min();
        [
            rail_moving.then(|| now + crate::rail::FRAME),
            // A window nobody can see owes no frames.
            (self.sidebar.sweep.sliding && !self.view.window_hidden).then(|| now + SWEEP_FRAME),
            self.sidebar.wakeup,
            self.notices.deadline(now),
            self.term.session_save_due,
            self.view.cursor_turns_at,
            clipboard_due,
            access_due,
            self.prefs.watch.as_ref().map(|watch| watch.due),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}
