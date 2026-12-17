//! The prompt drawn again after a change of width. A shell waiting at
//! its prompt draws it again on SIGWINCH (zsh's line editor, bash's
//! readline, fish): it goes back to where it believes the prompt's
//! row is, clears to the end of the screen and draws it. It believes
//! the prompt is laid out at the width it last drew at, so it moves up
//! as many rows as the cursor was below the prompt's row then. The
//! screen has reflowed the prompt to the new width since: moved up so
//! far, the shell lands on another row, and a prompt is left in pieces
//! (narrower) or the output over it is cleared (wider).
//!
//! So, as kitty and Ghostty do, the terminal clears the prompt itself
//! and puts the cursor as far below the prompt's row as it was before:
//! the shell's move up lands on that row. Done only while the shell
//! waits at a prompt it marked, which it draws again.

use alacritty_terminal::vte::ansi::{ClearMode, Handler};

use super::{Dimensions, TerminalState, num};

impl TerminalState {
    /// How many rows the cursor is below the first row of its line,
    /// while the shell waits at a prompt it marked: as far as the
    /// shell will move up to draw it again. `None` otherwise.
    pub(super) fn rows_below_the_prompt(&self) -> Option<usize> {
        if !self.integration_active() || self.tracker.live_prompt().is_none() {
            return None;
        }
        let cursor = i64::from(self.term.grid().cursor.point.line.0);
        Some(num::usize_from_i64(cursor - self.line_first_row(cursor)))
    }

    /// After the width changed: clear the cursor's line (the prompt,
    /// reflowed) to the end of the screen, and put the cursor `below`
    /// rows under its first row, at the left edge, scrolling the screen
    /// if that is past its foot. The shell, moving up `below` rows,
    /// draws the prompt there.
    pub(super) fn clear_for_the_redraw(&mut self, below: usize) {
        let cursor = i64::from(self.term.grid().cursor.point.line.0);
        // A line begun in the history is cleared from the screen's top.
        let first = self.line_first_row(cursor).max(0);
        self.term.goto(num::i32_from_i64(first), 0);
        self.term.clear_screen(ClearMode::Below);
        for _ in 0..below {
            self.term.linefeed();
        }
        self.settle_history();
    }

    /// The first row of the line grid `row` is on: up while the row
    /// above wraps onto it, no higher than the history's top.
    fn line_first_row(&self, row: i64) -> i64 {
        let top = -num::i64_from_usize(self.term.grid().history_size());
        let mut first = row;
        while first > top && self.row_wraps(first - 1) {
            first -= 1;
        }
        first
    }
}
