use std::error::Error;
use std::fmt;

use crate::error::FileError;

// A change that was not written. The file is as it was: whole, with
// no part of the change in it.
#[derive(Debug)]
pub enum WriteError {
    // Nothing is there to change. Flux makes no file of its own
    // accord.
    NoFile,
    // The file as it stands is not one Flux reads, so it is not one
    // Flux changes.
    Unread(FileError),
    // The person made it so, and it stays so.
    ReadOnly,
    // In an older format. Its keys may not be this format's, and a
    // line written under today's name could mean something else to
    // the migration that reads the file next.
    Older { version: usize, current: usize },
    // The same text that read as TOML could not be taken apart to be
    // changed.
    NotEditable(Box<dyn Error + Send + Sync>),
    NotATable(String),
    // The key holds a table of its own, which is no value to replace.
    NotAValue { table: String, key: String },
    Unwritten(std::io::Error),
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFile => write!(f, "there is no file to change"),
            Self::Unread(_) => write!(f, "the file as it stands cannot be used"),
            Self::ReadOnly => write!(f, "the file is read-only"),
            Self::Older { version, current } => write!(
                f,
                "the file is version {version}, and only one at version {current} is changed"
            ),
            Self::NotEditable(_) => write!(f, "the file could not be taken apart to change it"),
            Self::NotATable(table) => write!(f, "`{table}` in the file is not a table"),
            Self::NotAValue { table, key } => {
                write!(f, "`{key}` under [{table}] is a table, not a value")
            }
            Self::Unwritten(_) => write!(f, "the file could not be written"),
        }
    }
}

impl Error for WriteError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unread(source) => Some(source),
            Self::NotEditable(source) => Some(source.as_ref()),
            Self::Unwritten(source) => Some(source),
            Self::NoFile
            | Self::ReadOnly
            | Self::Older { .. }
            | Self::NotATable(_)
            | Self::NotAValue { .. } => None,
        }
    }
}
