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

// Asked what it is before it is opened: opening a pipe waits until
// something writes into it. No more is read than such a file may hold,
// whatever it said its size was.
pub(crate) fn read(file: &Path) -> Result<Option<Vec<u8>>, Why> {
    let Some(about) = look(file)? else {
        return Ok(None);
    };
    if !about.is_file() {
        return Err(Why::NotAFile);
    }
    let system = |error: std::io::Error| Why::System(error.kind());
    let mut bytes = Vec::new();
    let count = File::open(file)
        .map_err(system)?
        .take(MOST_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(system)?;
    if u64::try_from(count).is_ok_and(|count| count > MOST_BYTES) {
        return Err(Why::TooBig);
    }
    Ok(Some(bytes))
}
