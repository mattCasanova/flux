use std::error::Error;
use std::fmt;
use std::io::{ErrorKind, Write as _};
use std::path::Path;

use toml::Table;

use crate::error::FileError;
use crate::format::Format;
use crate::read::parse;

// A file that was not made. Nothing is there that was not there
// before.
#[derive(Debug)]
pub enum CreateError {
    // The text to put in it is not a file Flux reads, so it does not
    // become a person's file.
    NotReadable(FileError),
    // Never written over: it is the person's.
    Exists,
    Unwritten(std::io::Error),
}

impl fmt::Display for CreateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotReadable(_) => write!(f, "what was to go in the file cannot be read back"),
            Self::Exists => write!(f, "a file is there already"),
            Self::Unwritten(_) => write!(f, "the file could not be written"),
        }
    }
}

impl Error for CreateError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::NotReadable(source) => Some(source),
            Self::Unwritten(source) => Some(source),
            Self::Exists => None,
        }
    }
}

// One of Flux's files where there is none, with its folder if that is
// missing too, holding `text` and never over a file that is there.
// The text is read first, as `parse` reads it, and what it reads as
// is given back: the file just made need not be read again.
pub fn create(file: &Path, text: &str, format: &Format) -> Result<Table, CreateError> {
    let table = parse(text, format).map_err(CreateError::NotReadable)?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(CreateError::Unwritten)?;
    }
    // Made only if it is not there, in one step: a second Flux
    // starting at the same moment cannot have its file written over.
    let mut made = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
        .map_err(|error| match error.kind() {
            ErrorKind::AlreadyExists => CreateError::Exists,
            _ => CreateError::Unwritten(error),
        })?;
    let written = made
        .write_all(text.as_bytes())
        .and_then(|()| made.sync_all());
    if let Err(error) = written {
        // Half a file would be read as the person's at the next start.
        if let Err(left) = std::fs::remove_file(file) {
            log::warn!("could not remove the half-made {}: {left}", file.display());
        }
        return Err(CreateError::Unwritten(error));
    }
    Ok(table)
}
