//! Clearing the pane down to its prompt (Cmd+K), and the step it
//! shares with a program's own wipe of the history (`CSI 3 J`).

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::Line;
use alacritty_terminal::vte::ansi::{ClearMode, Handler};
use flux_types::num;

use super::TerminalState;
use crate::spans::AbsRow;

impl TerminalState {
    /// Wipe the scrollback and every finished block, and keep the
    /// live prompt: the pane's own clear (Cmd+K). True if it cleared.
    ///
    /// The history goes as a program's `CSI 3 J` takes it. Then, as
    /// that does not, so do the blocks still on the screen: their
    /// rows are blanked and their spans forgotten, so neither the
    /// view, the block keys nor a search finds them again. The view
    /// is at the tail, starts at the prompt, and has no block picked
    /// out, no search and no selection. Nothing is written to the
    /// shell, which stays at its prompt as it was.
    ///
    /// False, with nothing changed and the reason logged, while a
    /// full-screen program has the screen, while a command runs, or
    /// when the shell is not at a prompt it marked: there is then no
    /// prompt to keep, or a command that would end on rows that are
    /// gone.
    pub fn clear_to_prompt(&mut self) -> bool {
        if let Some(why) = self.busy() {
            log::info!("the pane is not cleared: {why}");
            return false;
        }
        let Some(prompt_start) = self.tracker.keep_only_live_prompt() else {
            log::info!("the pane is not cleared: the shell is not at a prompt it marked");
            return false;
        };
        let history_before = self.term.grid().history_size();
        // What `CSI 3 J` does to the grid: the history goes, the view
        // goes back to the tail, and a selection reaching into it
        // goes too.
        self.term.clear_screen(ClearMode::Saved);
        self.history_gone(history_before);
        self.blank_rows_above(prompt_start);
        self.view_floor = prompt_start;
        self.selected_block = None;
        self.search = None;
        self.term.selection = None;
        true
    }

    /// Why the pane's output is not the shell's to clear now, if it
    /// is not: a full-screen program has the screen, or a command is
    /// running.
    fn busy(&self) -> Option<&'static str> {
        if self.is_alt_screen() {
            Some("a full-screen program has the screen")
        } else if self.command_open {
            Some("a command is running")
        } else {
            None
        }
    }

    /// The main screen's history, `history_before` lines of it, has
    /// been wiped: the blocks that lived there go, and the view
    /// reaches no higher than the top of the screen.
    pub(super) fn history_gone(&mut self, history_before: usize) {
        self.tracker.history_cleared(history_before);
        self.view_floor = self.screen_top();
    }

    /// Blank the screen's rows above `prompt_start`, the first row of
    /// the live prompt: what the blocks before it left there.
    fn blank_rows_above(&mut self, prompt_start: AbsRow) {
        let grid = self.term.grid();
        let rows = num::i64_from_usize(grid.screen_lines());
        let line = self
            .tracker
            .line(grid.history_size(), prompt_start)
            .clamp(0, rows);
        self.term
            .grid_mut()
            .reset_region(..Line(num::i32_from_i64(line)));
    }
}
