//! What each block ran: the line submitted at its prompt, kept with
//! the block only when it is certain that line is what ran.
//!
//! The pane says when a line has gone to the shell, Enter and all
//! (`TerminalState::submitted`). The line then waits ([`Pending`])
//! for the shell's `C`, which takes it onto the block that `C`
//! opens ([`Ran`]). The grid's echo of a command is never read for
//! this: it is a display string, cut short and joined with spaces.
//!
//! **A line waits only while that submit is the last thing Flux
//! sent the shell from the box.** Any submit while a line waits
//! makes it unknown, a blank line or a comment too (such a line only
//! never starts one): two lines cannot be told apart from a command
//! that raced its `C`, or from a shell with no marks yet. Every
//! other byte the box sends at a prompt (Ctrl+C or another control
//! key) lets the line go (`forget_submitted`): bash starts a command
//! for some of them. (An empty Enter sends nothing at a prompt with
//! marks; at one with none it is a submit.) A block with no line is
//! accepted; a block with another block's line is the one thing
//! that must not happen.
//!
//! Known and left:
//!
//! - A command entered in parts at a continuation prompt keeps no
//!   line: that is two submits. One buffer of several lines (Shift
//!   and Enter in the box) is one submit, kept whole.
//! - After bash's failed history expansion (`!nosuch`) or a fish
//!   syntax error the shell prints a prompt with no `C` and no `D`.
//!   The line waits on, and the next command keeps none. Lost,
//!   never wrong.
//! - A blank line or a comment, then a line sent before the shell
//!   has read the first: bash (and zsh, for a comment) starts a
//!   command for the blank, and that start takes the line. The
//!   window is the time the shell takes to read what it is sent.
//! - `!!` and aliases are kept as typed, not as the shell expanded
//!   them.
//! - A nested shell with Flux's script closes the outer command's
//!   block at its first `D`; one without never closes it. `clear`
//!   can take its own block with it. A change of width under the
//!   alternate screen can lose a block. A block whose header reads
//!   as a line of an open block's output can be found there after a
//!   change of width, as its exit code can. In each, the line goes
//!   with the block.
//! - A folder over `ssh` reads as the same path here (OSC 7 keeps
//!   the path and drops the host).

use std::path::{Path, PathBuf};

use super::{Span, SpanTracker};

/// The longest line a block keeps, in bytes. A longer one is not
/// cut (a cut command is another command): the block says it was
/// too long.
const KEEP_MOST: usize = 64 * 1024;

/// What a block ran, as far as Flux is certain. Set at the block's
/// `C`, and only there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ran {
    /// No `C` opened the block: the shell ran nothing (a blank
    /// Enter, a Ctrl+C at the prompt).
    Nothing,
    /// The one line submitted for it, and the folder the shell said
    /// it was in when the line was sent.
    Kept {
        line: String,
        folder: Option<PathBuf>,
    },
    /// A command ran, and which line it was is not known.
    NotKept,
    /// The line was longer than [`KEEP_MOST`].
    TooLong,
}

/// A line sent to the shell whose `C` has not been seen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Pending {
    /// None waits.
    #[default]
    None,
    /// One line, and the folder the shell was in when it was sent.
    Line {
        line: String,
        folder: Option<PathBuf>,
    },
    /// More than one line was sent: which one the next `C` runs is
    /// not known.
    Unknown,
}

/// A block as the tracker holds it: its rows, and what it ran.
/// Whatever drops or rebuilds the span drops or rebuilds what it
/// ran with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub span: Span,
    pub ran: Ran,
}

/// What "Re-run block" finds for the block it acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rerun {
    /// There is no block to run again.
    NoBlock,
    /// The line submitted for the block, and the folder the shell
    /// said it was in then, if it had said.
    Line {
        /// The line, whole, as it was sent.
        line: String,
        /// The shell's folder when the line was sent.
        folder: Option<PathBuf>,
    },
    /// The block ran a command, and Flux kept no line for it.
    NotKept,
    /// The block's line was too long to keep.
    TooLong,
}

impl Entry {
    /// A block that has run nothing yet.
    pub(crate) const fn new(span: Span) -> Self {
        Self {
            span,
            ran: Ran::Nothing,
        }
    }
}

impl Ran {
    /// What re-running a block that ran this finds. A block that ran
    /// nothing has nothing to run again.
    pub(crate) fn rerun(&self) -> Rerun {
        match self {
            Self::Nothing => Rerun::NoBlock,
            Self::Kept { line, folder } => Rerun::Line {
                line: line.clone(),
                folder: folder.clone(),
            },
            Self::NotKept => Rerun::NotKept,
            Self::TooLong => Rerun::TooLong,
        }
    }
}

impl Pending {
    /// `line` went to the shell in `folder`. A second line before a
    /// `C` makes both unknown: there is no joining them. A blank
    /// line, or one that is only a comment, starts nothing, since
    /// the shell runs nothing for it; but sent while a line waits it
    /// makes that one unknown too. Bash can start a command for it
    /// (its prompt's own hooks), and that start must not take the
    /// line waiting from before.
    fn submitted(&mut self, line: &str, folder: Option<PathBuf>) {
        let trimmed = line.trim_start();
        let runs_nothing = trimmed.is_empty() || trimmed.starts_with('#');
        *self = match self {
            Self::None if runs_nothing => Self::None,
            Self::None => Self::Line {
                line: line.to_string(),
                folder,
            },
            Self::Line { .. } | Self::Unknown => Self::Unknown,
        };
    }

    /// A `C` opened a command: what it ran. Nothing waits after.
    pub(super) fn take(&mut self) -> Ran {
        match std::mem::take(self) {
            Self::Line { line, .. } if line.len() > KEEP_MOST => Ran::TooLong,
            Self::Line { line, folder } => Ran::Kept { line, folder },
            Self::Unknown | Self::None => Ran::NotKept,
        }
    }

    /// A `C` came while a command already runs, and opens nothing.
    /// What ran cannot be told from it, so a line waiting goes.
    pub(super) fn drop_at_a_second_start(&mut self) {
        if std::mem::take(self) != Self::None {
            log::warn!(
                "a command's start came while one runs, with a line waiting for its start; the line is not kept"
            );
        }
    }
}

impl SpanTracker {
    /// `line` went to the shell, Enter and all, with the shell in
    /// `folder`.
    pub(crate) fn submitted(&mut self, line: &str, folder: Option<&Path>) {
        self.pending.submitted(line, folder.map(Path::to_path_buf));
    }

    /// No line waits for a `C` any more: the box sent the shell a key
    /// since (Ctrl+C, or another control key).
    pub(crate) fn forget_submitted(&mut self) {
        self.pending = Pending::None;
    }

    /// Every block, oldest first, with what it ran.
    pub(crate) fn entries(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.spans.iter()
    }
}

#[cfg(test)]
mod tests;
