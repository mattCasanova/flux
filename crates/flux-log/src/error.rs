use std::error::Error;
use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::constants::LOG_ENV;

type Cause = Box<dyn Error + Send + Sync>;

#[derive(Debug)]
pub enum LogError {
    Folder { path: PathBuf, cause: io::Error },
    LevelNotText(String),
    Logger(Cause),
}

impl fmt::Display for LogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
            Self::LevelNotText(_) => None,
        }
    }
}
