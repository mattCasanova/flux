//! What each block ran: the line submitted at its prompt, kept with
//! the block only when it is certain that line is what ran.
//!
//! The pane says when a line has gone to the shell, Enter and all
//! (`TerminalState::submitted`). The line then waits ([`Pending`])
//! for the shell's `C`, which takes it onto the block that `C`
//! opens ([`Ran`]), with the folder the shell last said (OSC 7). The
//! shell says its folder before the prompt it reads the line at, so
//! that is the folder the line ran in; at the submit, the folder may
//! not have come yet (bash and zsh write it apart from the `D` before
//! it). The grid's echo of a command is never read for this: it is a
//! display string, cut short and joined with spaces.
//! A block with no line is accepted; a block with another block's
//! line is the one thing that must not happen.
//!
//! **A line waits only while that submit is the last of the user's
//! input to reach the shell, and nothing sits before it.** Every
//! submit sets what waits: the line, when it is a command sent whole
//! and nothing waits before it; unknown, when it is a second line,
//! a blank line or a comment, or a line after keys. Two lines cannot
//! be told apart from a command that raced its `C`, or from a shell
//! with no marks yet; and bash starts a command for a blank line or
//! a comment, a start that must take no line. A `C` takes what
//! waits; a `D` that closes a block no `C` opened (the shell read a
//! line and ran nothing) lets it go.
//!
//! The user's other input on the main screen, which the pane tells
//! at each door it writes it through, may sit on the shell's own
//! line, past the next Enter the shell reads: keys typed to a
//! running command or sent from the box at a prompt, a paste, a
//! mouse report, part of a submit. (`ls⏎git st` typed while `sleep`
//! runs: the shell runs `ls`, then `git st` with the next submit
//! added; Ctrl+P behind a line the shell has not read recalls a line
//! the next submit is added to.) So no start takes them, and every
//! block keeps no line until the next submit, which makes what waits
//! unknown. Ctrl+C alone is the terminal's interrupt key, which
//! throws away what waited to be read: sent to a running command,
//! nothing waits after it. Sent from the box at a prompt, the shell
//! throws its line away too and marks it (the table below): what
//! waits is unknown until those marks settle it, so a line sent
//! before them is lost, never kept by bash's start for the Ctrl+C. A
//! program on the alternate screen reads its own keys: what waits is
//! left as it was. An empty Enter, which the box keeps back, sends
//! nothing and changes nothing.
//!
//! The shells' marks for what is sent at an empty prompt, as a live
//! run of bash 3.2 and zsh 5.9 with Flux's scripts and no rc files
//! showed them (fish from its script, not run: a new prompt, `A B`,
//! for each but a command):
//!
//! | Sent                  | bash        | zsh                    |
//! |-----------------------|-------------|------------------------|
//! | Enter, spaces, Ctrl+J | `C D A B`   | `D A B`                |
//! | Ctrl+C                | `C D;1 A B` | `D;130 A B`            |
//! | `# note`              | `C D A B`   | `D A B`; `C D;127 A B` without `interactivecomments` |
//! | Ctrl+L                | `A B`       | `A B`                  |
//! | Ctrl+O                | nothing     | `D A B`                |
//! | Esc                   | nothing     | nothing                |
//!
//! With programs that read what is sent to them, the one known road
//! to a wrong line is a race: `a` submitted, `b` submitted, `a`
//! starts and ends, `c` submitted before `b` starts; `b`'s block
//! keeps `c`. `c` has to be typed and entered after Flux has applied
//! `D(a)` and before the shell reads the queued `b`, and `b` had to
//! be submitted before `C(a)` arrived, since keys go raw while `a`
//! runs. Its twin in bash: Ctrl+C sent raw to a command that has
//! ended, its end not yet read by Flux; bash takes it at its prompt
//! and gives a start for it, which keeps a line submitted before
//! that start arrives. Each needs a line entered in the time the
//! shell takes to act on what came before it.
//!
//! Roads to a wrong line through a program that leaves input unread,
//! known and left:
//!
//! - A full-screen program that quits with keys unread leaves them
//!   on the shell's line, with what waits as it was.
//! - Where Ctrl+C is not the interrupt key (ISIG off, or INTR moved
//!   off 0x03) under a program that is not reading, it throws
//!   nothing away, yet nothing is said to wait.
//! - The terminal's answers to a program's queries (device
//!   attributes, the cursor's place) leave what waits as it was:
//!   the program that asked reads them, and a prompt that asks at
//!   every draw would otherwise cost every line. A program that
//!   quits before it reads its answer leaves those bytes on the
//!   shell's line.
//!
//! Known and left, lost and never wrong:
//!
//! - The command after a main-screen program you typed into and did
//!   not end with Ctrl+C (a REPL, Claude Code left by `/exit`) keeps
//!   no line; nor does any start before it, nor the first after a
//!   control key other than Ctrl+C from the box at a prompt, nor a
//!   line submitted between Ctrl+C at a prompt and the shell's marks
//!   for it.
//! - Bash closes a block for Ctrl+C or a comment at the prompt, with
//!   a start and an end: it keeps no line, and running it again says
//!   so.
//! - A command entered in parts at a continuation prompt keeps no
//!   line: that is two submits. One buffer of several lines (Shift
//!   and Enter in the box) is one submit, kept whole when the shell
//!   takes it as one paste; sent raw, it keeps none.
//! - After bash's failed history expansion (`!nosuch`) or a fish
//!   syntax error the shell prints a prompt with no `C` and no `D`;
//!   after zsh's `HIST_VERIFY` or bash's `histreedit` the line is back
//!   on the shell's own line. The line waits on, and the next command
//!   keeps none.
//! - In fish a comment, a line of spaces, or Ctrl+C at the prompt
//!   gives no `C` and no `D` (from its script, not run): what waits
//!   stays unknown, and the command after keeps no line.
//! - `!!` and aliases are kept as typed, not as the shell expanded
//!   them.
//! - A nested shell with Flux's script closes the outer command's
//!   block at its first `D`; one without never closes it. `clear`
//!   can take its own block with it. A change of width under the
//!   alternate screen can lose a block. In each, the line goes with
//!   the block.
//! - A block whose header reads as a line of an open block's output
//!   can be found there after a change of width, as its exit code
//!   can, and a block found one place off lands on its neighbour's
//!   rows. It keeps its line only where the rows found hold its
//!   whole text as it was (`state/reflow.rs`).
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
    /// it was in when it started it.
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
    /// One line.
    Line(String),
    /// Which line the next `C` runs is not known: more than one was
    /// sent, or a blank or a comment, or a line after keys.
    Unknown,
    /// Keys or a paste of the user's, or part of a submit, may sit
    /// on the shell's line past the next Enter it reads. No start
    /// takes them: each keeps no line while they wait. The next
    /// submit's Enter ends the line they sit on, and makes what waits
    /// unknown.
    Typed,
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
    /// said it was in when it started the line, if it had said.
    Line {
        /// The line, whole, as it was sent.
        line: String,
        /// The shell's folder when it started the line.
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
    /// `line` went to the shell. It waits, to be kept,
    /// only when it is a command and nothing waits before it; any
    /// other submit leaves what waits unknown. A second line is not
    /// joined to the first. A blank line or a comment runs nothing,
    /// but bash starts a command for it all the same (its prompt's
    /// own hooks), and that start must take no line: not one sent
    /// before it, nor one sent after it that the shell had not read.
    fn submitted(&mut self, line: &str) {
        let trimmed = line.trim_start();
        let runs_nothing = trimmed.is_empty() || trimmed.starts_with('#');
        *self = match self {
            Self::None if !runs_nothing => Self::Line(line.to_string()),
            Self::None | Self::Line(_) | Self::Unknown | Self::Typed => Self::Unknown,
        };
    }

    /// A `C` opened a command in `folder`, as the shell last said
    /// it: what it ran. Nothing waits after, unless keys wait that the
    /// start did not take.
    pub(super) fn take(&mut self, folder: Option<&Path>) -> Ran {
        match std::mem::take(self) {
            Self::Line(line) if line.len() > KEEP_MOST => Ran::TooLong,
            Self::Line(line) => Ran::Kept {
                line,
                folder: folder.map(Path::to_path_buf),
            },
            Self::Unknown | Self::None => Ran::NotKept,
            Self::Typed => {
                *self = Self::Typed;
                Ran::NotKept
            }
        }
    }

    /// A `D` closed a block no `C` opened: the shell read a line and
    /// ran nothing. A line waiting goes with it; keys that waited
    /// past it wait on.
    pub(super) fn end_with_no_start(&mut self) {
        if *self != Self::Typed {
            *self = Self::None;
        }
    }

    /// A `C` came while a command already runs, and opens nothing.
    /// What ran cannot be told from it, so a line waiting is not kept
    /// by the next start either. The shell did not read the user's
    /// input for it: what else waits is left as it was.
    pub(super) fn drop_at_a_second_start(&mut self) {
        if matches!(self, Self::Line(_)) {
            *self = Self::Unknown;
            log::warn!(
                "a command's start came while one runs, with a line waiting for its start; the line is not kept"
            );
        }
    }
}

impl SpanTracker {
    /// `line` went to the shell, Enter and all.
    pub(crate) fn submitted(&mut self, line: &str) {
        self.pending.submitted(line);
    }

    /// Keys or a paste of the user's, or part of a submit, went to
    /// the shell: they may sit on its line (`Pending::Typed`).
    pub(crate) fn typed(&mut self) {
        self.pending = Pending::Typed;
    }

    /// All that waited to be read was thrown away (Ctrl+C to a
    /// running command): nothing waits.
    pub(crate) fn queue_thrown_away(&mut self) {
        self.pending = Pending::None;
    }

    /// Ctrl+C at a prompt: the shell throws its line away, and its
    /// own marks for that settle what waits (a start takes it, an
    /// end with no start lets it go). A line sent before those marks
    /// must not be kept by them: until then what waits is unknown.
    pub(crate) fn interrupted_at_prompt(&mut self) {
        self.pending = Pending::Unknown;
    }

    /// Every block, oldest first, with what it ran.
    pub(crate) fn entries(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.spans.iter()
    }
}

#[cfg(test)]
mod tests;
