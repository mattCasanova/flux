//! Clearing the pane down to its prompt (Cmd+K), and the step it
//! shares with a program's own wipe of the history (`CSI 3 J`).
//!
//! Left as they are, by decision:
//! - A width change right after a clear drops the prompt's span until
//!   the shell marks a new prompt, as a width change does to any
//!   prompt.
//! - A `CSI 3 J` that arrives after a clear moves the view's floor up
//!   to the top of the screen, onto rows the clear has already
//!   blanked.
//! - The app's sidebar card still names the last command run.
//! - On Linux, a full-screen program is sent the chord's byte, as with
//!   any chord that acts only at the prompt: the program has the keys.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Line;
use alacritty_terminal::vte::ansi::{ClearMode, Handler};
use flux_types::num;

use super::TerminalState;
use crate::spans::AbsRow;

/// What a clear keeps of the screen: the lines from `top`, the live
/// prompt's first row, down to `bottom`, the lower of the prompt's
/// last row and the shell's cursor. `prompt_start` is `top` as the
/// tracker counts rows.
#[derive(Debug, Clone, Copy)]
struct Kept {
    prompt_start: AbsRow,
    top: Line,
    bottom: Line,
}

impl TerminalState {
    /// Wipe the scrollback and every finished block, and keep the
    /// live prompt: the pane's own clear (Cmd+K). True if it cleared.
    ///
    /// The history goes as a program's `CSI 3 J` takes it. Then, as
    /// that does not, so do the blocks still on the screen: their
    /// rows are blanked and their spans forgotten, so neither the
    /// view, the block keys nor a search finds them again. What was
    /// drawn below the shell's line and left there goes too. The view
    /// is at the tail, starts at the prompt, and has no block picked
    /// out, no search and no selection. Nothing is written to the
    /// shell, which stays at its prompt as it was.
    ///
    /// False, with nothing changed and the reason logged, while a
    /// full-screen program has the screen, while a command runs, when
    /// the shell is not at a prompt it marked, or when that prompt is
    /// not all on the screen (taller than it, or pushed up by output
    /// written while the shell waited): there is then no prompt to
    /// keep whole, or a command that would end on rows that are gone.
    pub fn clear_to_prompt(&mut self) -> bool {
        let kept = match self.what_a_clear_keeps() {
            Ok(kept) => kept,
            Err(why) => {
                log::info!("the pane is not cleared: {why}");
                return false;
            }
        };
        let history_before = self.term.grid().history_size();
        // What `CSI 3 J` does to the grid: the history goes, the view
        // goes back to the tail, and a selection reaching into it
        // goes too.
        self.term.clear_screen(ClearMode::Saved);
        self.history_gone(history_before);
        self.tracker.keep_only_live_prompt();
        self.blank_all_but(kept);
        self.view_floor = kept.prompt_start;
        self.selected_block = None;
        self.search = None;
        self.term.selection = None;
        true
    }

    /// The rows a clear would keep now: the shell's line, from the
    /// live prompt's first row down to the lower of its last row and
    /// the cursor (below the prompt is what the line editor wrote,
    /// which it does not write again). Or why the pane is not to be
    /// cleared: a full-screen program has the screen, a command is
    /// running, no prompt is marked, or the prompt is not all on the
    /// screen.
    fn what_a_clear_keeps(&self) -> Result<Kept, &'static str> {
        if self.is_alt_screen() {
            return Err("a full-screen program has the screen");
        }
        if self.command_open {
            return Err("a command is running");
        }
        let Some((start, end)) = self.tracker.live_prompt() else {
            return Err("the shell is not at a prompt it marked");
        };
        let grid = self.term.grid();
        let history = grid.history_size();
        let (top, last) = (
            self.tracker.line(history, start),
            self.tracker.line(history, end),
        );
        // The prompt's last row is never above its first.
        if top < 0 {
            return Err("the prompt is not all on the screen");
        }
        let lines = num::i64_from_usize(grid.screen_lines());
        if last >= lines {
            log::error!(
                "the live prompt is marked to end on line {last}, below the screen's {lines} lines"
            );
            return Err("the prompt is marked below the screen");
        }
        let cursor = i64::from(grid.cursor.point.line.0);
        Ok(Kept {
            prompt_start: start,
            top: Line(num::i32_from_i64(top)),
            bottom: Line(num::i32_from_i64(last.max(cursor))),
        })
    }

    /// The main screen's history, `history_before` lines of it, has
    /// been wiped: the blocks that lived there go, and the view
    /// reaches no higher than the top of the screen.
    pub(super) fn history_gone(&mut self, history_before: usize) {
        self.tracker.history_cleared(history_before);
        self.view_floor = self.screen_top();
    }

    /// Blank every row of the screen but `kept`'s: what the blocks
    /// before the prompt left above it, and what was drawn below the
    /// shell's line and left there (a list of choices, a message).
    /// The cursor stays where it is.
    fn blank_all_but(&mut self, kept: Kept) {
        let grid = self.term.grid_mut();
        grid.reset_region(..kept.top);
        let below = kept.bottom + 1;
        // `reset_region` wants its first line on the screen.
        if below < num::i32_from_usize(grid.screen_lines()) {
            grid.reset_region(below..);
        }
    }
}
