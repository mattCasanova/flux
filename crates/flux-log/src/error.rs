use std::error::Error;
use std::io;
use std::path::PathBuf;

use crate::constants::LOG_ENV;

type Cause = Box<dyn Error + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum LogError {
    #[error("could not make the folder {}", .path.display())]
    Folder {
        path: PathBuf,
        #[source]
        cause: io::Error,
    },
    #[error("{LOG_ENV} is not text: {0}")]
    LevelNotText(String),
    #[error("the log would not start")]
    Logger(#[source] Cause),
}
