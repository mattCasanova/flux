use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::constants::{LOG_ENV, STATE_ENV};

type Cause = Box<dyn Error + Send + Sync>;

#[derive(Debug)]
pub enum LogError {
    NoHome,
    Folder { path: PathBuf, cause: io::Error },
    LevelNotText(String),
    Logger(Cause),
}

impl fmt::Display for LogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHome => write!(
                f,
                "no folder for the log: neither {STATE_ENV} nor HOME names one"
            ),
            Self::Folder { path, .. } => write!(f, "could not make the folder {}", path.display()),
            Self::LevelNotText(raw) => write!(f, "{LOG_ENV} is not text: {raw}"),
            Self::Logger(_) => f.write_str("the log would not start"),
        }
    }
}

impl Error for LogError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Folder { cause, .. } => Some(cause),
            Self::Logger(cause) => Some(cause.as_ref()),
            Self::NoHome | Self::LevelNotText(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::io;

    use super::LogError;

    #[test]
    fn a_folder_that_cannot_be_made_keeps_the_systems_reason() {
        let error = LogError::Folder {
            path: "/nowhere/flux".into(),
            cause: io::Error::from(io::ErrorKind::PermissionDenied),
        };
        assert_eq!(error.to_string(), "could not make the folder /nowhere/flux");
        let cause = error.source().expect("the cause is kept");
        assert_eq!(cause.to_string(), "permission denied");
    }

    #[test]
    fn no_home_has_no_cause() {
        assert!(LogError::NoHome.source().is_none());
    }
}
