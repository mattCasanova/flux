use std::fs::{File, OpenOptions, Permissions};
use std::io::{Error, ErrorKind, Read as _, Result as IoResult, Seek as _, SeekFrom, Write as _};
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::path::Path;

use crate::constants::{PERMISSIONS, PRIVATE_FILE};
use crate::private::keep_folders;

// It names no file: what a person's own is called is theirs, and whoever asks
// knows which it was.
#[derive(Debug, thiserror::Error)]
pub enum AppendError {
    #[error("its folder could not be made a private one")]
    Folder(#[source] Error),
    #[error("it is no plain file")]
    NotAFile,
    #[error("it could not be opened")]
    Unopened(#[source] Error),
    #[error("it could not be kept from others")]
    NotPrivate(#[source] Error),
    #[error("it could not be kept for this write")]
    Unlocked(#[source] Error),
    #[error("it could not be written")]
    Unwritten(#[source] Error),
}

// A line put at the end of a file that nobody but the person can read or
// write, nor any folder from `under` down to it. It is made where it is not
// there. The line goes in one write at whatever is then the end, so two who
// add at once do not run their lines together.
//
// Where a write was once cut short, by a full disk say, the last line has no
// end. `ends_a_cut_line` is then put before this one, in the same write.
pub fn append_private(
    under: &Path,
    file: &Path,
    line: &str,
    ends_a_cut_line: &str,
) -> Result<(), AppendError> {
    keep_folders(under, file).map_err(|(_, error)| AppendError::Folder(error))?;
    // Opening a pipe waits until something reads from it.
    match std::fs::metadata(file) {
        Ok(about) if !about.is_file() => return Err(AppendError::NotAFile),
        Err(error) if error.kind() != ErrorKind::NotFound => {
            return Err(AppendError::Unopened(error));
        }
        Ok(_) | Err(_) => {}
    }
    let mut opened = OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .mode(PRIVATE_FILE)
        .open(file)
        .map_err(AppendError::Unopened)?;
    keep_private(&opened).map_err(AppendError::NotPrivate)?;
    // The last byte can change between the check and the write, and a
    // second writer would then end a line that was never cut.
    opened.lock().map_err(AppendError::Unlocked)?;
    let is_cut = is_cut(&mut opened).map_err(AppendError::Unopened)?;
    let before = if is_cut { ends_a_cut_line } else { "" };
    opened
        .write_all([before, line].concat().as_bytes())
        .map_err(AppendError::Unwritten)
}

fn keep_private(file: &File) -> IoResult<()> {
    if file.metadata()?.permissions().mode() & PERMISSIONS == PRIVATE_FILE {
        return Ok(());
    }
    file.set_permissions(Permissions::from_mode(PRIVATE_FILE))
}

fn is_cut(file: &mut File) -> IoResult<bool> {
    if file.metadata()?.len() == 0 {
        return Ok(false);
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last = [0];
    file.read_exact(&mut last)?;
    Ok(last != *b"\n")
}
