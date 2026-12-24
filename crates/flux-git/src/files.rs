use std::fs::{self, File, Metadata};
use std::io::{ErrorKind, Read as _};
use std::path::Path;

use crate::constants::MOST_BYTES;
use crate::error::Why;

// None where nothing is there.
pub(crate) fn look(path: &Path) -> Result<Option<Metadata>, Why> {
    match fs::metadata(path) {
        Ok(about) => Ok(Some(about)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Why::System(error.kind())),
    }
}

// No more is read than such a file may hold, whatever it said its size was.
pub(crate) fn read(file: &Path) -> Result<Option<Vec<u8>>, Why> {
    match read_start(file, MOST_BYTES)? {
        Some((_, true)) => Err(Why::TooBig),
        Some((bytes, false)) => Ok(Some(bytes)),
        None => Ok(None),
    }
}

// Up to so many bytes, and whether there are more. Asked what it is before
// it is opened: opening a pipe waits until something writes into it.
pub(crate) fn read_start(file: &Path, most: u64) -> Result<Option<(Vec<u8>, bool)>, Why> {
    let Some(about) = look(file)? else {
        return Ok(None);
    };
    if !about.is_file() {
        return Err(Why::NotAFile);
    }
    let system = |error: std::io::Error| Why::System(error.kind());
    let mut bytes = Vec::new();
    let mut opened = File::open(file).map_err(system)?;
    opened
        .by_ref()
        .take(most)
        .read_to_end(&mut bytes)
        .map_err(system)?;
    let more = opened.read(&mut [0]).map_err(system)?;
    Ok(Some((bytes, more > 0)))
}
