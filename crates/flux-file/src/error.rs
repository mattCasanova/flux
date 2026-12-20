use std::error::Error;
use std::fmt;

use crate::constants::VERSION;

// A file that gives no table. Nothing in it is used: the caller's
// defaults stand in, and the file is left as it is.
#[derive(Debug)]
pub enum FileError {
    Unreadable(std::io::Error),
    NotAFile,
    TooBig {
        bytes: u64,
        most: u64,
    },
    NotToml {
        line: Option<usize>,
        source: toml::de::Error,
    },
    // Written as it is in the file: text, a fraction, zero.
    NotAVersion(String),
    // Written by a Flux newer than this one, in a format it cannot
    // know, so no part of it is guessed at.
    Newer {
        version: i64,
        current: usize,
    },
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(_) => write!(f, "could not be read"),
            Self::NotAFile => write!(f, "not a plain file"),
            Self::TooBig { bytes, most } => {
                write!(f, "{bytes} bytes, far too big: the most is {most}")
            }
            Self::NotToml {
                line: Some(line), ..
            } => write!(f, "not valid TOML (line {line})"),
            Self::NotToml { line: None, .. } => write!(f, "not valid TOML"),
            Self::NotAVersion(written) => write!(
                f,
                "`{VERSION}` is {written}: it must be a whole number from 1 up, or left out"
            ),
            Self::Newer { version, current } => write!(
                f,
                "version {version}, from a newer Flux: this one reads up to version {current}"
            ),
        }
    }
}

impl Error for FileError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unreadable(source) => Some(source),
            Self::NotToml { source, .. } => Some(source),
            Self::NotAFile | Self::TooBig { .. } | Self::NotAVersion(_) | Self::Newer { .. } => {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::io;

    use super::FileError;

    #[test]
    fn a_file_that_cannot_be_read_keeps_the_systems_reason() {
        let error = FileError::Unreadable(io::Error::from(io::ErrorKind::PermissionDenied));
        assert_eq!(error.to_string(), "could not be read");
        let cause = error.source().expect("the cause is kept");
        assert_eq!(cause.to_string(), "permission denied");
    }

    #[test]
    fn each_refusal_says_what_is_wrong_and_has_no_cause() {
        for (error, said) in [
            (FileError::NotAFile, "not a plain file"),
            (
                FileError::TooBig {
                    bytes: 2000,
                    most: 1024,
                },
                "2000 bytes, far too big: the most is 1024",
            ),
            (
                FileError::NotAVersion("\"two\"".to_owned()),
                "`version` is \"two\": it must be a whole number from 1 up, or left out",
            ),
            (
                FileError::Newer {
                    version: 3,
                    current: 2,
                },
                "version 3, from a newer Flux: this one reads up to version 2",
            ),
        ] {
            assert_eq!(error.to_string(), said);
            assert!(error.source().is_none(), "{said}");
        }
    }
}
