use std::io::ErrorKind;
use std::time::Duration;

use thiserror::Error;

// Why git gave no answer. It names no folder and holds nothing git
// printed, so whoever logs it may say it as it is; and two of a kind are
// equal, so they may say it once.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum Unasked {
    #[error("git is not installed: no program of its name was found")]
    NoGit,
    #[error("{what} could not be run: {why}")]
    Broken { what: Asked, why: ErrorKind },
    #[error("{what} took longer than {limit:?} and was stopped")]
    TimedOut { what: Asked, limit: Duration },
    #[error("{what} failed, with exit code {code}")]
    Failed { what: Asked, code: i32 },
    #[error("{what} was ended by a signal")]
    Killed { what: Asked },
    #[error("git printed what Flux does not read")]
    Unread(#[from] flux_changes::Unread),
    #[error("git named a repository's work tree in a way Flux does not read")]
    NoRoot,
    // The repository's `core.worktree` names another folder, whose files
    // git would list.
    #[error("git gives a folder a work tree that does not hold it")]
    RootElsewhere,
    #[error("a repository names a filter that Flux cannot turn off, so git is asked nothing")]
    OddFilter,
    #[error("a repository names more filters than Flux reads, so git is asked nothing")]
    TooManyFilters,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum Asked {
    #[error("git rev-parse")]
    Root,
    #[error("git config")]
    Filters,
    #[error("git status")]
    Status,
    #[error("git diff --numstat")]
    Counts,
}
