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

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use super::WriteError;
    use crate::error::FileError;

    #[test]
    fn a_message_leaves_its_cause_to_the_chain() {
        let unread = WriteError::Unread(FileError::NotAFile);
        assert_eq!(unread.to_string(), "the file as it stands cannot be used");
        assert_eq!(
            unread.source().map(ToString::to_string).as_deref(),
            Some("not a plain file")
        );
        let unwritten = WriteError::Unwritten(std::io::Error::other("disk full"));
        assert_eq!(unwritten.to_string(), "the file could not be written");
        assert_eq!(
            unwritten.source().map(ToString::to_string).as_deref(),
            Some("disk full")
        );
    }

    #[test]
    fn a_message_names_the_table_and_the_key_it_could_not_set() {
        assert_eq!(
            WriteError::NotATable("sidebar".to_owned()).to_string(),
            "`sidebar` in the file is not a table"
        );
        let nested = WriteError::NotAValue {
            table: "sidebar".to_owned(),
            key: "width".to_owned(),
        };
        assert_eq!(
            nested.to_string(),
            "`width` under [sidebar] is a table, not a value"
        );
        assert!(nested.source().is_none());
    }

    #[test]
    fn an_older_file_says_both_versions() {
        let older = WriteError::Older {
            version: 1,
            current: 2,
        };
        assert_eq!(
            older.to_string(),
            "the file is version 1, and only one at version 2 is changed"
        );
    }
}
