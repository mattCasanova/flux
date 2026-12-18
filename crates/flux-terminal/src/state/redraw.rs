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
//!
//! A prompt Flux heads (the shell drew nothing between its marks) is
//! opened there again too, as it was, for the clear took nothing of it
//! and a shell does not always draw: bash 5 can miss a SIGWINCH that
//! comes as it shows the prompt, and then nothing would mark it, and
//! its block would have no heading. When the shell does draw, its own
//! mark takes the place of this one. A prompt the shell drew is
//! cleared, and only the shell can draw and mark it again.

use alacritty_terminal::vte::ansi::{ClearMode, Handler};

use super::{Dimensions, TerminalState, num};

/// What a change of width leaves a shell waiting at a prompt it
/// marked to draw again.
#[derive(Debug, Clone, Copy)]
pub(super) struct Redraw {
    /// How many rows the cursor is below the first row of its line: as
    /// far as the shell will move up to draw the prompt again.
    below: usize,
    waiting: Waiting,
}

/// The prompt the shell waits at, as a change of width finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Waiting {
    /// The shell drew it: cleared, to be drawn and marked by the shell.
    Drawn,
    /// Flux heads it, marked on the cursor's line: opened there again.
    Headed,
    /// Flux heads it, marked over the cursor's line (bash's second line
    /// of input, under `PS2`), which the shell draws again with no
    /// mark: lost to the change.
    HeadedAbove,
}

impl TerminalState {
    /// What the shell will draw again after a change of width, while it
    /// waits at a prompt it marked; `None` otherwise.
    pub(super) fn redraw_to_come(&self) -> Option<Redraw> {
        if !self.integration_active() {
            return None;
        }
        let prompt = self.tracker.waiting_prompt()?;
        let cursor = i64::from(self.term.grid().cursor.point.line.0);
        let first = self.line_first_row(cursor);
        let history = self.term.grid().history_size();
        let waiting = if !prompt.drew_no_prompt() {
            Waiting::Drawn
        } else if self.tracker.line(history, prompt.prompt_start) >= first {
            Waiting::Headed
        } else {
            Waiting::HeadedAbove
        };
        Some(Redraw {
            below: num::usize_from_i64(cursor - first),
            waiting,
        })
    }

    /// After the width changed: clear the cursor's line (the prompt,
    /// reflowed) to the end of the screen, open a prompt Flux heads on
    /// its first row, and put the cursor `below` rows under that, at the
    /// left edge, scrolling the screen if that is past its foot. The
    /// shell, moving up `below` rows, draws the prompt there.
    pub(super) fn clear_for_the_redraw(&mut self, redraw: Redraw) {
        let cursor = i64::from(self.term.grid().cursor.point.line.0);
        // A line begun in the history is cleared from the screen's top.
        let first = self.line_first_row(cursor).max(0);
        self.term.goto(num::i32_from_i64(first), 0);
        self.term.clear_screen(ClearMode::Below);
        self.reopen_the_prompt(first, redraw.waiting);
        for _ in 0..redraw.below {
            self.term.linefeed();
        }
        self.settle_history();
    }

    /// A prompt Flux heads opened on grid line `first` as it was
    /// (nothing between its marks), for the change of width put back
    /// only blocks that ran. One marked over the cursor's line is lost,
    /// as no mark comes for it, and said so.
    fn reopen_the_prompt(&mut self, first: i64, waiting: Waiting) {
        match waiting {
            Waiting::Drawn => return,
            Waiting::Headed => {}
            Waiting::HeadedAbove => {
                log::debug!(
                    "a change of width lost the waiting prompt: it is marked over the line it waits on"
                );
                return;
            }
        }
        let history = self.term.grid().history_size();
        let row = self.tracker.abs(history, num::i32_from_i64(first));
        self.tracker.prompt_start(row);
        self.tracker.prompt_end(row, 0);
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
