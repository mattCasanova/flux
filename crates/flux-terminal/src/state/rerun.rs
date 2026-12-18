//! Running a block again: the line each block ran, as the pane hands
//! it in and as "Re-run block" takes it back (see `spans/ran.rs`).

use super::{Rerun, TerminalState};
use crate::spans::Ran;

/// The byte Ctrl+C sends: the terminal's interrupt key.
const CTRL_C: u8 = 0x03;

impl TerminalState {
    /// `line` has gone to the shell, every byte of it and the Enter
    /// after it. The block the shell's next `C` opens keeps it, if no
    /// other line went first, with the folder the shell last said it
    /// was in at that `C`.
    pub fn submitted(&mut self, line: &str) {
        self.tracker.submitted(line);
    }

    /// What git says of the repository at `folder`, as the app last
    /// read it: a block the shell starts there from now shows it in
    /// its heading. `None` when the folder is in none, or git has not
    /// said; a block started in another folder shows none.
    pub fn git_is(&mut self, folder: &std::path::Path, git: Option<flux_types::GitState>) {
        self.tracker.git_is(folder, git);
    }

    /// A submit went in parts: several lines sent raw, which the
    /// shell runs one by one, or a write that failed part way. What
    /// is left may sit on the shell's line, and the blocks keep no
    /// line until the next submit.
    pub fn submitted_in_parts(&mut self) {
        self.tracker.typed();
    }

    /// A write to the program failed, whole or part way. What reached
    /// the shell's line is not known: a part of keys or a paste, or
    /// keys that a Ctrl+C that never went was to throw away. So no
    /// block keeps a line until the next submit, after a write on the
    /// alternate screen too, whose program may leave what it did not
    /// read to the shell.
    pub fn write_failed(&mut self) {
        self.tracker.typed();
    }

    /// The user's `keys` went to the program, as written: keys, a
    /// mouse report. On the main screen the shell's own line may now
    /// hold them, past the next Enter it reads: no block keeps a line
    /// until the next submit. Ctrl+C alone is the terminal's
    /// interrupt key, which throws away what waited to be read: sent
    /// to a running command, nothing waits after it. Sent from the
    /// box at a prompt, the shell throws its line away too and marks
    /// that (bash with a start and an end, zsh with an end alone),
    /// and its marks settle what waits: until then it is the
    /// interrupt's. Every other key, Ctrl+L too, is the shell's to
    /// read: what it does there Flux cannot know (bash in vi insert
    /// mode puts Ctrl+L on the line as text), so the next command
    /// keeps no line. A program on the alternate screen reads its
    /// keys itself: what waits is left as it was.
    pub fn keys_sent(&mut self, keys: &[u8]) {
        if self.is_alt_screen() {
            return;
        }
        match (keys == [CTRL_C], self.is_executing()) {
            (true, true) => self.tracker.queue_thrown_away(),
            (true, false) => self.tracker.interrupted_at_prompt(),
            (false, _) => self.tracker.typed(),
        }
    }

    /// The user pasted to the program: [`TerminalState::keys_sent`]
    /// for keys that are never Ctrl+C alone.
    pub fn paste_sent(&mut self) {
        if !self.is_alt_screen() {
            self.tracker.typed();
        }
    }

    /// What "Re-run block" finds: the line of the block picked out,
    /// or with none picked, of the newest block that ran and ended.
    /// When that block kept no line it says why; it does not reach
    /// back to an older block. With blocks off there are none.
    #[must_use]
    pub fn block_to_rerun(&self) -> Rerun {
        if !self.blocks_enabled {
            return Rerun::NoBlock;
        }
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
