//! A pane's writes to the clipboard (OSC 52), held to one in a
//! window of time.
//!
//! A program can ask ten thousand times a second, each in a read of
//! its own. Every write but the last would be replaced at once, so
//! the first is carried out as it comes, and for a window after it
//! the pane's later writes wait: only the last of them is kept, and
//! it is carried out when the window ends. No write that would have
//! stayed on the clipboard is lost, and the clipboard is written at
//! most once a window for each pane.

use std::time::{Duration, Instant};

/// How long after a write is carried out the pane's next ones wait.
pub const CLIPBOARD_WINDOW: Duration = Duration::from_millis(100);

/// A write to carry out: the text, and how many writes it is the
/// last of (itself counted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardWrite {
    /// What to put on the clipboard.
    pub text: String,
    /// How many writes the program made, of which this is the last.
    pub writes: usize,
}

/// One pane's writes to the clipboard: when the window that follows
/// the last one carried out ends, and the write waiting for it.
#[derive(Debug, Default)]
pub struct ClipboardWrites {
    /// A write is carried out as it comes only from this moment on.
    waits_until: Option<Instant>,
    /// The last write that came inside the window.
    held: Option<ClipboardWrite>,
}

impl ClipboardWrites {
    /// A program wrote `text` at `now`, the last of `writes` it made
    /// in one batch of output. The write to carry out at once, if no
    /// window is open: one opens. Inside a window the write is kept
    /// in place of the one already waiting, and stands for that one's
    /// writes too.
    pub fn wrote(&mut self, text: String, writes: usize, now: Instant) -> Option<ClipboardWrite> {
        let mut write = ClipboardWrite { text, writes };
        // (One still waiting after its window ended was not asked
        // for in time: the newer write replaces it all the same.)
        if let Some(earlier) = self.held.take() {
            write.writes += earlier.writes;
        }
        if self.waits_until.is_some_and(|until| now < until) {
            self.held = Some(write);
            return None;
        }
        self.waits_until = Some(now + CLIPBOARD_WINDOW);
        Some(write)
    }

    /// The write that waited, if its window has ended by `now`: it is
    /// carried out, and a new window opens behind it.
    pub fn due(&mut self, now: Instant) -> Option<ClipboardWrite> {
        if self.deadline().is_none_or(|at| now < at) {
            return None;
        }
        self.waits_until = Some(now + CLIPBOARD_WINDOW);
        self.held.take()
    }

    /// When the write that waits is to be carried out. `None` with
    /// none waiting.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        self.held.as_ref().and(self.waits_until)
    }

    /// The write that waits, whatever the time: for a pane whose
    /// shell has ended, which has no later moment to carry it out in.
    pub const fn take_waiting(&mut self) -> Option<ClipboardWrite> {
        self.held.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(text: &str, writes: usize) -> ClipboardWrite {
        ClipboardWrite {
            text: text.into(),
            writes,
        }
    }

    const MS: Duration = Duration::from_millis(1);
    /// A millisecond short of the window.
    const ALMOST: Duration = Duration::from_millis(99);

    /// The first write is carried out as it comes. The ones in the
    /// window after it wait, and the last of them is carried out
    /// when the window ends, counted with the ones it replaced.
    #[test]
    fn the_first_write_is_carried_out_and_the_last_in_its_window_waits() {
        let start = Instant::now();
        let mut pane = ClipboardWrites::default();
        assert_eq!(pane.deadline(), None);
        assert_eq!(pane.due(start), None);
        assert_eq!(pane.wrote("a".into(), 1, start), Some(write("a", 1)));
        assert_eq!(pane.deadline(), None, "nothing waits yet");
        assert_eq!(pane.wrote("b".into(), 1, start), None);
        assert_eq!(pane.wrote("c".into(), 3, start + 50 * MS), None);
        let end = start + CLIPBOARD_WINDOW;
        let early = start + ALMOST;
        assert_eq!(pane.wrote("d".into(), 1, early), None);
        assert_eq!(pane.deadline(), Some(end));
        assert_eq!(pane.due(early), None, "a moment early");
        assert_eq!(pane.deadline(), Some(end));
        assert_eq!(pane.due(end), Some(write("d", 5)));
        assert_eq!(pane.deadline(), None);
        assert_eq!(pane.due(end + CLIPBOARD_WINDOW), None, "carried out once");
    }

    /// The write carried out at a window's end opens the next
    /// window: a write just after it waits in turn. With a window
    /// over and nothing waiting, a write is carried out as it comes.
    #[test]
    fn a_write_carried_out_late_opens_a_window_of_its_own() {
        let start = Instant::now();
        let mut pane = ClipboardWrites::default();
        assert_eq!(pane.wrote("a".into(), 1, start), Some(write("a", 1)));
        assert_eq!(pane.wrote("b".into(), 1, start + MS), None);
        // The timer ran a little late.
        let late = start + CLIPBOARD_WINDOW + 7 * MS;
        assert_eq!(pane.due(late), Some(write("b", 1)));
        assert_eq!(pane.wrote("c".into(), 1, late + ALMOST), None);
        assert_eq!(pane.deadline(), Some(late + CLIPBOARD_WINDOW));
        assert_eq!(pane.due(late + CLIPBOARD_WINDOW), Some(write("c", 1)));
        let idle = late + CLIPBOARD_WINDOW * 2;
        assert_eq!(pane.wrote("d".into(), 2, idle), Some(write("d", 2)));
        assert_eq!(pane.wrote("e".into(), 1, idle + ALMOST), None);
    }

    /// A write that comes at the very end of a window, with one
    /// still waiting that no timer carried out, is carried out in
    /// its place and stands for it.
    #[test]
    fn a_write_at_a_windows_end_replaces_the_one_that_still_waited() {
        let start = Instant::now();
        let mut pane = ClipboardWrites::default();
        assert_eq!(pane.wrote("a".into(), 1, start), Some(write("a", 1)));
        assert_eq!(pane.wrote("b".into(), 4, start + MS), None);
        let end = start + CLIPBOARD_WINDOW;
        assert_eq!(pane.wrote("c".into(), 1, end), Some(write("c", 5)));
        assert_eq!(pane.deadline(), None);
        assert_eq!(pane.wrote("d".into(), 1, end + MS), None, "a new window");
        assert_eq!(pane.deadline(), Some(end + CLIPBOARD_WINDOW));
    }

    /// A pane that is going takes its waiting write with it at once.
    #[test]
    fn the_waiting_write_can_be_taken_before_its_time() {
        let start = Instant::now();
        let mut pane = ClipboardWrites::default();
        assert_eq!(pane.take_waiting(), None);
        assert_eq!(pane.wrote("a".into(), 1, start), Some(write("a", 1)));
        assert_eq!(pane.take_waiting(), None);
        assert_eq!(pane.wrote("b".into(), 2, start), None);
        assert_eq!(pane.take_waiting(), Some(write("b", 2)));
        assert_eq!(pane.deadline(), None);
        assert_eq!(pane.due(start + CLIPBOARD_WINDOW), None);
    }
}
