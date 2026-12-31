use std::fmt::{Display, Formatter, Result as FmtResult};
use std::io::Error;
use std::num::TryFromIntError;
use std::path::PathBuf;

use flux_file::KeepError;
use flux_mux::BadLayout;

use crate::constants::VERSION;
use crate::session::Session;

// Which part of the file a line is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    File,
    Tab,
    Node,
    Pane,
    Split,
}

impl Display for Holder {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(match self {
            Self::File => "the file",
            Self::Tab => "a tab",
            Self::Node => "a tab's room",
            Self::Pane => "a pane",
            Self::Split => "a split",
        })
    }
}

// A saved layout that could not be read. Nothing of the file's own
// text is in it: a layout holds folder names, which a shell reported.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum Unread {
    #[error("it is {bytes} bytes, far more than any real one")]
    TooLong { bytes: usize },
    // Counted from one, as an editor counts them.
    #[error("it is not TOML{}", .line.map_or_else(String::new, |line| format!(", at line {line}")))]
    NotToml { line: Option<usize> },
    #[error("it is version {found}, and this Flux reads version {VERSION}")]
    Version { found: i64 },
    #[error("{holder} has no `{key}`")]
    Missing { holder: Holder, key: &'static str },
    #[error("{holder} has a `{key}` that is not {wanted}")]
    Wrong {
        holder: Holder,
        key: &'static str,
        wanted: &'static str,
    },
    #[error("{holder} holds a line this Flux does not know")]
    Unknown { holder: Holder },
    #[error("a tab's splits go deeper than a tab has panes")]
    TooDeep,
    #[error("it holds tabs that cannot be built")]
    Bad(#[from] BadLayout),
}

// A layout that could not be written as text.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum Unwritten {
    // Checked first, so that what is written is always read back.
    #[error("it holds tabs that could not be built again")]
    Bad(#[from] BadLayout),
    #[error("a number in it is too large to write")]
    Number(#[from] TryFromIntError),
    #[error("it is {bytes} bytes as text, more than is read back")]
    TooLong { bytes: usize },
}

// The saved session could not be made this Flux's own.
#[derive(Debug, thiserror::Error)]
pub enum Unclaimed {
    #[error("{} could not be made", .0.display())]
    Folder(PathBuf, #[source] Error),
    #[error("{} could not be opened", .0.display())]
    Unopened(PathBuf, #[source] Error),
    #[error("{} could not be locked", .0.display())]
    Unlocked(PathBuf, #[source] Error),
}

// There was a saved layout, and no tabs came of it.
#[derive(Debug, thiserror::Error)]
pub enum NotRestored {
    #[error("Flux stopped while loading it last time")]
    DiedLoading,
    #[error("{} could not be moved aside to load", .0.display())]
    Unmoved(PathBuf, #[source] Error),
    #[error("{} is no plain file", .0.display())]
    NotAFile(PathBuf),
    #[error("{} is in the way, and could not be moved or removed", .0.display())]
    InTheWay(PathBuf),
    #[error("{} could not be read", .0.display())]
    Unreadable(PathBuf, #[source] Error),
    #[error("the saved layout could not be used")]
    Unread(#[from] Unread),
}

#[derive(Debug, thiserror::Error)]
pub enum NotSaved {
    #[error("the layout could not be written down")]
    Unwritten(#[from] Unwritten),
    #[error("the layout could not be kept")]
    Unkept(#[from] KeepError),
}

// The thread that saves did not start. The session comes back with it,
// but where the system has the thread after all.
#[derive(Debug, thiserror::Error)]
#[error("the thread that saves the layout did not start")]
pub struct NotStarted {
    pub session: Option<Session>,
    #[source]
    pub cause: Error,
}
