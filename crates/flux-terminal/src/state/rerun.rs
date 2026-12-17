//! Running a block again: the line each block ran, as the pane hands
//! it in and as "Re-run block" takes it back (see `spans/ran.rs`).

use super::{Rerun, TerminalState};
use crate::spans::Ran;

impl TerminalState {
    /// `line` has gone to the shell, every byte of it and the Enter
    /// after it. The block the shell's next `C` opens keeps it, if no
    /// other line went first.
    pub fn submitted(&mut self, line: &str) {
        let folder = self.block_capture.cwd();
        self.tracker.submitted(line, folder);
    }

    /// Input went to the shell that is not one whole line Flux
    /// keeps (keys, a paste, a mouse report, lines sent raw), or the
    /// box kept back an empty Enter: the shell's next command is not
    /// known, and the block it opens keeps no line.
    pub fn next_start_unknown(&mut self) {
        self.tracker.next_start_unknown();
    }

    /// What "Re-run block" finds: the line of the block picked out,
    /// or with none picked, of the newest block that ran and ended.
    /// When that block kept no line it says why; it does not reach
    /// back to an older block.
    #[must_use]
    pub fn block_to_rerun(&self) -> Rerun {
        let Some(id) = self.selected_block else {
            let newest = self
                .tracker
                .entries()
                .rev()
                .find(|entry| entry.span.is_closed() && entry.ran != Ran::Nothing);
            return match newest {
                Some(newest) => newest.ran.rerun(),
                None => Rerun::NoBlock,
            };
        };
        let picked = self
            .tracker
            .entries()
            .find(|entry| entry.span.prompt_start == id);
        let Some(picked) = picked else {
            log::warn!("the block picked out (row {id}) is gone; there is no block to run again");
            return Rerun::NoBlock;
        };
        picked.ran.rerun()
    }
}
