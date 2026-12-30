use std::ffi::OsStr;
use std::path::PathBuf;
use std::time::Duration;

use crate::ask::{Call, ask};
use crate::constants::{ACCOUNTS, GETENT, ID, LIMIT, ON_A_MAC, OWN_NUMBER, WHOLE_RECORD};
use crate::error::{Asked, Unasked};
use crate::record::{number_of, shell_of};

// How a system is asked for the record of the account a program runs as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    // A Mac: `id -P` prints it.
    Whole { id: PathBuf },
    // Linux: `id -u` prints the account's number, and `getent passwd`
    // the record of that number.
    ByNumber { id: PathBuf, getent: PathBuf },
}

impl Kept {
    #[must_use]
    pub fn on_this_system() -> Self {
        if ON_A_MAC {
            Self::Whole { id: ID.into() }
        } else {
            Self::ByNumber {
                id: ID.into(),
                getent: GETENT.into(),
            }
        }
    }
}

// The account Flux runs as, as the system has it on record now, which
// `chsh` changes and the environment of a login session does not follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    kept: Kept,
    limit: Duration,
}

impl Account {
    #[must_use]
    pub fn on_this_system() -> Self {
        Self::kept(Kept::on_this_system())
    }

    #[must_use]
    pub const fn kept(kept: Kept) -> Self {
        Self { kept, limit: LIMIT }
    }

    // Each program started is given this long.
    #[must_use]
    pub fn within(self, limit: Duration) -> Self {
        Self { limit, ..self }
    }

    // The shell the record names. It waits on a program, so it is for a
    // thread that may, or for before anything is drawn.
    pub fn shell(&self) -> Result<PathBuf, Unasked> {
        let limit = self.limit;
        match &self.kept {
            Kept::Whole { id } => {
                let what = Asked::Record;
                let record = ask(&Call {
                    what,
                    program: id,
                    arguments: &[OsStr::new(WHOLE_RECORD)],
                    limit,
                })?;
                shell_of(&record, what)
            }
            Kept::ByNumber { id, getent } => {
                let printed = ask(&Call {
                    what: Asked::Number,
                    program: id,
                    arguments: &[OsStr::new(OWN_NUMBER)],
                    limit,
                })?;
                let what = Asked::Entry;
                let record = ask(&Call {
                    what,
                    program: getent,
                    arguments: &[OsStr::new(ACCOUNTS), number_of(&printed)?],
                    limit,
                })?;
                shell_of(&record, what)
            }
        }
    }
}
