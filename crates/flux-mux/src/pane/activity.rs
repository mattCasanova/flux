//! What can be told of a pane's program from outside: at a prompt,
//! working or waiting, or what the program says of itself; and when
//! that picture can next change with no event to prompt it.

use crate::Pane;

/// A running program counts as waiting once it has been silent this
/// long (and is reading keys).
///
/// Longer than the repaint interval of
/// the usual periodic programs (`top` 1s, `htop` 1.5s, `watch` 2s),
/// so those read as working instead of flickering between the two.
pub const QUIET_AFTER: std::time::Duration = std::time::Duration::from_secs(3);

/// Output this soon after the user's own input is taken as the answer
/// to it — the echo of a key, the repaint after a resize.
pub const ECHO_WINDOW: std::time::Duration = std::time::Duration::from_millis(300);

/// A program started by the shell takes a moment to become the
/// terminal's foreground; its name is looked up again this long after
/// output, so a silent program (`sleep`, `ssh`) is named promptly.
pub const NAME_SETTLE: std::time::Duration = std::time::Duration::from_millis(200);

/// What a pane's program is doing, as far as can be told from outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    /// No command is running: the shell is at its prompt.
    AtPrompt,
    /// A command is running and producing output, or is not the kind
    /// that waits on keys (a build that is merely slow stays here).
    Working,
    /// A command is running, has the terminal in key-reading mode,
    /// and has been quiet for [`QUIET_AFTER`]: it is waiting for you.
    Waiting,
    /// The program says it has stopped for the person (OSC 7501
    /// `blocked`): it needs you, and why is in its report.
    Blocked,
    /// The program is running and says it has nothing going on (its
    /// own `idle`, `done` or `error`): an agent at its own prompt.
    Resting,
}

/// Classify a pane. `reading_keys` is the PTY in raw mode (no line
/// buffering or echo) — what an editor, a REPL or an agent sets, and a
/// compiler does not. `quiet_for` is the time since the last output.
#[must_use]
pub fn activity(
    executing: bool,
    reading_keys: bool,
    quiet_for: Option<std::time::Duration>,
) -> Activity {
    if !executing {
        return Activity::AtPrompt;
    }
    // Never having written anything counts as quiet from the start.
    let quiet = quiet_for.is_none_or(|quiet| quiet >= QUIET_AFTER);
    if reading_keys && quiet {
        Activity::Waiting
    } else {
        Activity::Working
    }
}

impl Pane {
    /// What this pane's program is doing at `now`.
    #[must_use]
    pub fn activity(&self, now: std::time::Instant) -> Activity {
        let executing = self.terminal.is_executing();
        // A program that says what it is doing is taken at its word;
        // the guess below is for the ones that say nothing.
        if executing && let Some(said) = self.terminal.program_status() {
            use flux_terminal::status::State;
            return match said.state {
                State::Blocked => Activity::Blocked,
                State::Working => Activity::Working,
                State::Idle | State::Done | State::Error => Activity::Resting,
            };
        }
        activity(
            executing,
            // Only worth a syscall when something is running.
            executing && self.pty.is_raw_mode(),
            self.last_output.map(|at| now.saturating_duration_since(at)),
        )
    }

    /// A program that reported its status and then died without a
    /// word (killed, or run by a script that carries on) leaves its
    /// last report behind. Here it is noticed: the program in front is
    /// no longer the one that was there while the reports came.
    ///
    /// Programs on the far side of `ssh` or `tmux` cannot be seen
    /// this way: their word stands until the command here ends.
    pub fn drop_status_of_a_program_that_left(&mut self) {
        if self.terminal.program_status().is_none() {
            self.said_by = None;
            return;
        }
        let in_front = self.pty.foreground_process_name();
        match (&self.said_by, in_front) {
            // Not yet named: a program just started is not at once
            // the terminal's foreground.
            (None, named) => self.said_by = named,
            (Some(spoke), Some(now)) if *spoke == now => {}
            (Some(_), _) => {
                self.terminal.forget_program_status();
                self.said_by = None;
            }
        }
    }

    /// The program wrote something at `now`.
    ///
    /// It counts as activity unless it is the program answering the
    /// user: output right after their input, from a program that was
    /// quiet until then (a key echoed by an editor or an idle agent).
    /// A program already at work stays at work however much is typed
    /// at it.
    pub fn note_output(&mut self, now: std::time::Instant) {
        self.last_byte = Some(now);
        let since = |at: std::time::Instant| now.saturating_duration_since(at);
        let just_typed = self.last_input.is_some_and(|at| since(at) < ECHO_WINDOW);
        let was_quiet = self.last_output.is_none_or(|at| since(at) >= QUIET_AFTER);
        if !(just_typed && was_quiet) {
            self.last_output = Some(now);
        }
    }

    /// The next moment the sidebar's picture of this pane can change
    /// with no event to prompt it: shortly after output, when the
    /// program the shell just started has become the foreground and
    /// can be named; and later, when a program that stays silent
    /// turns from working to waiting. `None` when neither lies ahead.
    #[must_use]
    pub fn next_sidebar_change(&self, now: std::time::Instant) -> Option<std::time::Instant> {
        if !self.terminal.is_executing() {
            return None;
        }
        // The name follows any byte (the shell's own "command started"
        // marker included, even when it came as the answer to Enter);
        // quiet is counted from the last real activity.
        let name = self.last_byte.map(|at| at + NAME_SETTLE);
        let quiet = self.last_output.map(|at| at + QUIET_AFTER);
        [name, quiet]
            .into_iter()
            .flatten()
            .filter(|at| *at > now)
            .min()
    }
}
