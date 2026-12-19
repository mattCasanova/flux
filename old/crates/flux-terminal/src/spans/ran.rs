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
//! waits. A `D` that closes a block no `C` opened says the shell
//! read a line and ran nothing; it does not say the line is gone.
//! Zsh puts the line back on its own line to be looked over
//! (`HIST_VERIFY` after `!!`, `echo !!` or `^a^b`; `!!:p`; its
//! `correct` prompt), and the next submit is added to it. So after
//! a submit that `D` leaves what waits typed; it lets go only what
//! Ctrl+C at a prompt left.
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
//! waits is the interrupt's own until those marks settle it (bash's
//! start keeps no line; zsh's end lets it go), so a line sent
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
//! With `setopt hist_verify` (oh-my-zsh sets it), zsh gives `D A B`
//! for `!!` and puts the line it expands to back on its own line;
//! bash 3.2 with `histverify` gives `A B` alone (a live run,
//! 2026-12-17).
//!
//! With programs that read what is sent to them, the race once known
//! here is closed: `a` and `b` submitted before `a` starts, `a` ends,
//! and `c` submitted before `b` starts. Two lines were sent before
//! `a`'s start, so it leaves keys waiting, and `b`'s block keeps no
//! line, not `c`. Two of its kind are open. Each needs a line
//! entered between Flux reading one mark and the shell giving the
//! next: a prompt's draw, time enough for Up and Enter.
//!
//! - Ctrl+C sent raw to a command that has ended, its end not yet
//!   read by Flux: bash takes it at its prompt and gives a start for
//!   it, which keeps a line submitted after that end.
//! - Ctrl+C from the box at a prompt, behind a line sent and not yet
//!   read, where the Ctrl+C does not throw that line away (a shell
//!   that reads Ctrl+C as a key, ISIG off): the end for the Ctrl+C
//!   lets what waits go, and the queued line's start keeps a line
//!   submitted after that end.
//!
//! Roads to a wrong line through a program that leaves input unread,
//! or text Flux never sent, known and left:
//!
//! - Text put on the shell's line that Flux never sent (zsh's
//!   `print -z`, `navi` and the like): the next block keeps the line
//!   sent, and the shell ran it with that text in front.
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
//!   for it. Ctrl+L is such a key: most shells clear the screen for
//!   it, but a key is the shell's to read, and bash in vi insert mode
//!   puts it on the line as text, so the command after it keeps no
//!   line.
//! - Bash closes a block for Ctrl+C or a comment at the prompt, with
//!   a start and an end: it keeps no line, and running it again says
//!   so.
//! - A command entered in parts at a continuation prompt keeps no
//!   line: that is two submits. One buffer of several lines (Shift
//!   and Enter in the box) is one submit, kept whole when the shell
//!   takes it as one paste; sent raw, it keeps none.
//! - After bash's failed history expansion (`!nosuch`), bash's
//!   `histverify` or `histreedit`, or a fish syntax error, the shell
//!   prints a prompt with no `C` and no `D`: the line waits on, and
//!   the next two commands keep none (seen live in bash). The first
//!   is sent behind the line that waits (`Several`); its start leaves
//!   keys waiting (`Typed`), as the shell may hold that line still,
//!   so the second keeps none either. Behind another line sent before
//!   its start, bash may put the second back so too, unread when the
//!   first starts: two lines sent before a start keep no line, nor
//!   does the command after them.
//! - Zsh's end with no start after a submit leaves what waits typed,
//!   since the line may be back on the shell's own line (above).
//!   Where the line is gone, that costs the next command its line:
//!   in zsh the command after a parse error, `!nosuch`, a comment or
//!   a line of blanks keeps none.
//! - In fish a comment, a line of spaces, or Ctrl+C at the prompt
//!   gives no `C` and no `D` (by reading its script; fish was not
//!   run). By the code the next two commands keep no line, as above:
//!   what waits is `Unknown` or `Interrupted`, then `Several`, then
//!   `Typed`.
//! - Aliases are kept as typed, not as the shell expanded them. So is
//!   a line that expands under a changed `histchars`, which Flux does
//!   not know (`histchars='%^#'`, then `%%`).
//! - A line that may expand history (`!!`, `^a^b`) keeps none, in
//!   every shell, quoted or not ([`expands_history`]). Some the shell
//!   runs as sent keep none too: a `!` inside single quotes
//!   (`git commit -m 'feat!: x'`, `awk '!seen[$0]++'`), `$!` before a
//!   mark (`"$!"`), bash's `${!name}`, `#!` in a URL, and every such
//!   line in fish. Lost, never wrong.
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

use flux_types::GitState;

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
    /// The one line submitted for it, the folder the shell said it
    /// was in when it started it, and what git said of its repository.
    Kept {
        line: String,
        folder: Option<PathBuf>,
        git: Option<GitState>,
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
    /// More than one submit (or one behind Ctrl+C at a prompt) before
    /// a start: which line the next `C` runs is not known, and a line
    /// after it may still wait to be read. The shell may read that
    /// one and put it back on its own line with no mark (bash's
    /// `histverify`), so the start leaves keys waiting.
    Several,
    /// Ctrl+C alone went from the box at a prompt. The shell throws
    /// its line away and marks that: bash with a start, which keeps
    /// no line, and zsh with an end alone, which lets this go. Apart
    /// from `Unknown`, which an end with no start leaves typed.
    Interrupted,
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
            Self::Kept { line, folder, .. } => Rerun::Line {
                line: line.clone(),
                folder: folder.clone(),
            },
            Self::NotKept => Rerun::NotKept,
            Self::TooLong => Rerun::TooLong,
        }
    }
}

/// Whether the shell may expand history in `line`, so run another
/// line than the one sent: it starts with `^` (`^old^new`), or holds
/// a `!` followed by anything but a blank, `=`, `(` or the line's end
/// (`!!`, `!$`, `!-2`, `echo !!`). Zsh and bash with `HIST_VERIFY` or
/// `histverify` put the expanded line back to be looked over, too.
///
/// Read alike for every shell, and with no regard to quotes: the
/// cost is a line kept for none of `echo 'hi!x'`, `echo \!x`, or any
/// line with such a `!` in fish, which expands no history.
fn expands_history(line: &str) -> bool {
    if line.trim_start().starts_with('^') {
        return true;
    }
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '!'
            && chars
                .peek()
                .is_some_and(|next| !matches!(next, ' ' | '\t' | '=' | '('))
        {
            return true;
        }
    }
    false
}

impl Pending {
    /// `line` went to the shell. It waits, to be kept, only when it
    /// is a command the shell runs as sent and nothing waits before
    /// it; any other submit leaves what waits unknown, and one behind
    /// another, or behind Ctrl+C at a prompt, leaves several waiting.
    /// A second line is not joined to the first. A blank line or a
    /// comment runs nothing, but bash starts a command for it all the
    /// same (its prompt's own hooks), and that start must take no
    /// line: not one sent before it, nor one sent after it that the
    /// shell had not read. A line that may expand history is not run
    /// as sent ([`expands_history`]).
    fn submitted(&mut self, line: &str) {
        let trimmed = line.trim_start();
        let runs_nothing = trimmed.is_empty() || trimmed.starts_with('#');
        let as_sent = !runs_nothing && !expands_history(line);
        *self = match self {
            Self::None if as_sent => Self::Line(line.to_string()),
            Self::None | Self::Typed => Self::Unknown,
            Self::Line(_) | Self::Unknown | Self::Interrupted | Self::Several => Self::Several,
        };
    }

    /// A `C` opened a command in `folder`, as the shell last said
    /// it, with git saying `git` of its repository: what it ran.
    /// Nothing waits after, unless keys wait that the start did not
    /// take, or a line sent behind the one it started.
    pub(super) fn take(&mut self, folder: Option<&Path>, git: Option<&GitState>) -> Ran {
        match std::mem::take(self) {
            Self::Line(line) if line.len() > KEEP_MOST => Ran::TooLong,
            Self::Line(line) => Ran::Kept {
                line,
                folder: folder.map(Path::to_path_buf),
                git: git.cloned(),
            },
            Self::Unknown | Self::Interrupted | Self::None => Ran::NotKept,
            Self::Several | Self::Typed => {
                *self = Self::Typed;
                Ran::NotKept
            }
        }
    }

    /// A `D` closed a block no `C` opened: the shell read a line and
    /// ran nothing. That does not say the line is gone: zsh may hold
    /// it on its own line, where the next submit is added to it. So
    /// what waits becomes keys that wait, and so does nothing: the
    /// line read may be one a start already counted (`ls` and `!!`
    /// sent together: `ls`'s start took what waited, and `!!` puts
    /// `ls` back). Only the interrupt at a prompt, which threw the
    /// line away and which this end marks, leaves nothing waiting.
    pub(super) fn end_with_no_start(&mut self) {
        *self = match self {
            Self::Interrupted => Self::None,
            Self::None | Self::Line(_) | Self::Unknown | Self::Several | Self::Typed => Self::Typed,
        };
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
    /// must not be kept by them: until then what waits is the
    /// interrupt's.
    pub(crate) fn interrupted_at_prompt(&mut self) {
        self.pending = Pending::Interrupted;
    }

    /// Every block, oldest first, with what it ran.
    pub(crate) fn entries(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.spans.iter()
    }
}

#[cfg(test)]
mod tests;
