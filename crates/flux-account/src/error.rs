use std::io::ErrorKind;
use std::time::Duration;

use thiserror::Error;

// Why the account's shell is not known. It holds nothing of the record,
// which names a person, so whoever logs it may say it as it is.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum Unasked {
    #[error("{what} is not on this system")]
    NotThere { what: Asked },
    #[error("{what} could not be run: {why}")]
    Broken { what: Asked, why: ErrorKind },
    #[error("{what} took longer than {limit:?} and was stopped")]
    TimedOut { what: Asked, limit: Duration },
    #[error("{what} failed, with exit code {code}")]
    Failed { what: Asked, code: i32 },
    #[error("{what} was ended by a signal")]
    Killed { what: Asked },
    #[error("{what} printed more than a record holds")]
    TooMuch { what: Asked },
    #[error("{what} printed what Flux does not read")]
    Unread { what: Asked },
    #[error("the account's record names no shell")]
    NoShell,
    #[error("the account's record names a shell by no path from the root")]
    NotFromTheRoot,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum Asked {
    #[error("id -P")]
    Record,
    #[error("id -u")]
    Number,
    #[error("getent passwd")]
    Entry,
}
