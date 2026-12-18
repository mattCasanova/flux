//! What git says has changed in a repository, for the Changes page:
//! the files, each file's diff, the lines each gained and lost.
//!
//! Flux asks the `git` program and reads what it prints; it does not
//! read the repository itself, and it asks nothing that writes.
//! `ask.rs` is the one place `git` is started, with the settings
//! that keep a repository's config from running a program;
//! `calls.rs` says what each call asks; `summary.rs` puts the
//! answers together. The crate `flux-changes` turns git's output
//! into values, each a pure function from bytes: `status` the list,
//! `diff` a file's diff, `numstat` the counts of lines, `filters`
//! the repository's filter drivers.
//!
//! Every call waits for git, up to its time limit, so the page makes
//! none itself: it asks the [`Hub`], which runs each on a worker of a
//! `flux_work::Pool` and keeps the answers. `Git::root` once for a
//! tab's folder, then `Git::changes` and `Git::diff`, which take only
//! the `Root` that `Git::root` returns.
//!
//! Known, and left as they are:
//!
//! - A filter driver named only in the user's own config or the
//!   system's runs, as it does for the user's own `git status`. Only
//!   the repository's own drivers are turned off.
//! - A file one of those drivers handles may show as changed when it
//!   is not, and its diff shows the file as it is on disk:
//!   `Changes::filters_off` names the drivers, for the page to say so.
//! - Stopping git does not stop a filter program git has started. A
//!   git the kill cannot end within a second is left running.
//! - A call is cancelled through the `Cancel` it was given
//!   (`Git::cancelled_by`): one not started starts no git, and a git
//!   that runs is killed within a tick of the cancel, then reaped. A
//!   git that has ended by then keeps its answer. A `Git` given no
//!   `Cancel` runs to its end or its time limit.
//! - A `core.worktree` that names a folder above the one asked, even
//!   `/`, is taken as the root, and status lists that whole tree, as
//!   far as the time and byte limits let it.
//! - A `Root` is a path, and is not checked again when it is used: a
//!   folder replaced at that path later is read as it is then.
//! - Three guards keep a partial clone from fetching. Two hold
//!   whatever the repository's config says: `GIT_ALLOW_PROTOCOL`
//!   (no protocol is allowed) and, on git 2.44 and later,
//!   `GIT_NO_LAZY_FETCH=1`; `protocol.allow=never` holds only for a
//!   protocol the config gives no policy of its own. The tests take
//!   `GIT_NO_LAZY_FETCH` out to stand for an older git, and hold the
//!   first against a repository that allows `file`; that each is
//!   there is held by the test of the settings every call carries.
//! - With the file-system monitor and the untracked cache off, and
//!   every untracked file listed (`--untracked-files=all`), a very
//!   big repository can pass the five-second limit on every call:
//!   the page gets `AskError::TimedOut`, never an empty list (the
//!   doc of `ask::LIMIT` says how to show it).
//! - It was run against git 2.54 alone (Apple Git-157). On a git
//!   older than 2.44 a partial clone is held by `GIT_ALLOW_PROTOCOL`
//!   alone.
//! - Two guards keep an external diff program from running
//!   (`--no-ext-diff` on each diff, `diff.external=` on every call).
//!   The test of that trap passes with either; that each is there is
//!   held on its own: the first by the `diff.<driver>.command` trap,
//!   which only it stops, the second by the test of the settings.
//! - A bare repository, which `safe.bareRepository=explicit` refuses,
//!   is `Failed` with git's own line ("cannot use bare repository"),
//!   not `NotARepository`: it is a repository, and the line says why
//!   git will not use it. It has no work tree, so no changes either
//!   way.
//! - `core.autocrlf`, `core.eol` and `diff.algorithm` are still the
//!   repository's. They change the line ends a hunk shows, or which
//!   lines it pairs, as in the user's own `git diff`; they run no
//!   program and write nothing.
//! - The test harness's own check that its git takes `GIT_*` off is
//!   of the command it builds from a list of names, not of a run in
//!   a process started with `GIT_DIR`. Its one read of the real
//!   environment is a line in `plain_git_in`, and `scripts/gate.sh`,
//!   which the hooks run, takes `GIT_DIR` and the rest off first.
#![cfg(unix)]

pub(crate) mod ask;
pub(crate) mod calls;
mod hub;
pub(crate) mod summary;

pub use ask::Git;
pub use calls::{Root, Side};
pub use hub::{Hub, News, RootIs, Ticket};
pub use summary::{Changes, Count, File, Totals};

/// A local branch, as a status run reads it ([`Hub::branches`]).
pub use flux_changes::branches::Branch;

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use flux_changes::records::Unread;

/// Why git could not answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskError {
    /// The folder is in no git repository.
    NotARepository(PathBuf),
    /// git gave as the folder's root a work tree that does not hold
    /// it: the repository's `core.worktree` names another folder.
    RootElsewhere {
        /// The folder asked about.
        folder: PathBuf,
        /// The work tree git gave for it.
        root: PathBuf,
    },
    /// No program could be started by that name: git is not
    /// installed, or not where it was looked for.
    NoGit(PathBuf),
    /// git could not be started, or what it printed not read, for
    /// another reason.
    Broken {
        /// The call: `git status`.
        what: &'static str,
        /// What went wrong.
        error: String,
    },
    /// git ran past its time limit and was stopped.
    TimedOut {
        /// The call: `git status`.
        what: &'static str,
        /// The time limit it ran past.
        limit: Duration,
    },
    /// git ended with an exit code that is not an answer.
    Failed {
        /// The call: `git status`.
        what: &'static str,
        /// `None` when a signal ended it.
        code: Option<i32>,
        /// The first line it wrote to stderr.
        stderr: String,
    },
    /// git printed what Flux does not understand.
    Unread(Unread),
    /// `git status` gave no branch.
    NoBranch,
    /// A diff was asked of a side the file has no change on (named).
    NoSuchChange(String),
    /// A diff was asked of a folder git lists as untracked because it
    /// is a repository of its own (named): git does not look into it.
    OwnRepository(String),
    /// The repository names a filter driver with `=` in its name,
    /// whose programs Flux cannot turn off; so it asks git nothing.
    OddFilter(String),
    /// The answer was no longer wanted: git was stopped, or not
    /// started.
    Cancelled,
}

impl fmt::Display for AskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotARepository(folder) => {
                write!(f, "{} is not in a git repository", folder.display())
            }
            Self::RootElsewhere { folder, root } => write!(
                f,
                "git gives {} as the work tree of {}, which is not in it",
                root.display(),
                folder.display()
            ),
            Self::NoGit(program) => {
                write!(f, "git is not installed (no program {})", program.display())
            }
            Self::Broken { what, error } => write!(f, "{what} could not be run: {error}"),
            Self::TimedOut { what, limit } => {
                write!(
                    f,
                    "{what} took longer than {} seconds and was stopped",
                    limit.as_secs_f32()
                )
            }
            Self::Failed { what, code, stderr } => {
                match code {
                    Some(code) => write!(f, "{what} failed (exit code {code})")?,
                    None => write!(f, "{what} was ended by a signal")?,
                }
                if stderr.is_empty() {
                    Ok(())
                } else {
                    write!(f, ": {stderr}")
                }
            }
            Self::Unread(unread) => unread.fmt(f),
            Self::NoBranch => write!(f, "git status gave no branch"),
            Self::NoSuchChange(path) => write!(f, "{path} has no change on that side"),
            Self::OwnRepository(path) => write!(
                f,
                "{path} is a repository of its own: its changes are not this one's"
            ),
            Self::OddFilter(name) => write!(
                f,
                "the repository names a filter, {name:?}, that Flux cannot turn off, so it does not ask git"
            ),
            Self::Cancelled => write!(f, "the answer was no longer wanted, so git was stopped"),
        }
    }
}

#[cfg(test)]
mod tests;
