use std::fs::{self, File};
use std::io::{ErrorKind, Read as _, Seek as _, SeekFrom};
use std::path::Path;
use std::time::SystemTime;

use flux_history::Begins;

use crate::constants::MOST_BYTES;
use crate::fault::Fault;

// What tells a file that was written to from one that was not: when it was
// last, where the system says, and how long it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stamp {
    modified: Option<SystemTime>,
    length: u64,
}

#[derive(Debug)]
pub(crate) struct EndOfFile {
    pub(crate) bytes: Vec<u8>,
    pub(crate) begins: Begins,
}

// None where nothing is there. Asked before a file is opened, as opening a
// pipe waits until something writes into it. One made a pipe between the two
// holds the thread up all the same.
pub(crate) fn look(file: &Path) -> Result<Option<Stamp>, Fault> {
    match fs::metadata(file) {
        Ok(about) if about.is_file() => Ok(Some(Stamp {
            modified: about.modified().ok(),
            length: about.len(),
        })),
        Ok(_) => Err(Fault::NotAFile),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Fault::System(error.kind())),
    }
}

pub(crate) fn read_end(file: &Path, stamp: Stamp) -> Result<EndOfFile, Fault> {
    let system = |error: std::io::Error| Fault::System(error.kind());
    let mut opened = File::open(file).map_err(system)?;
    let past = stamp.length.saturating_sub(MOST_BYTES);
    opened.seek(SeekFrom::Start(past)).map_err(system)?;
    let mut bytes = Vec::new();
    opened
        .take(MOST_BYTES)
        .read_to_end(&mut bytes)
        .map_err(system)?;
    Ok(EndOfFile {
        bytes,
        begins: if past == 0 {
            Begins::AtTheStart
        } else {
            Begins::Anywhere
        },
    })
}
