use std::fs::{DirBuilder, Metadata, Permissions};
use std::io::{Error, ErrorKind, Result as IoResult};
use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use crate::constants::{PERMISSIONS, PRIVATE_FILE, PRIVATE_FOLDER};
use crate::write::replace;

// A private file that is not as it is to be.
#[derive(Debug, thiserror::Error)]
pub enum KeepError {
    #[error("{} could not be made a private folder", .0.display())]
    Folder(PathBuf, #[source] Error),
    // Whether it is as it is to be could not be told.
    #[error("{} could not be read", .0.display())]
    Unread(PathBuf, #[source] Error),
    #[error("{} could not be kept from others", .0.display())]
    NotPrivate(PathBuf, #[source] Error),
    #[error("{} could not be written", .0.display())]
    Unwritten(PathBuf, #[source] Error),
}

// A file that is all Flux's own, holding this text and no other,
// which nobody but the person can read or write, nor any folder from
// `under` down to it. What is as it is to be is left alone, so this
// is cheap to ask again; what is not is put right, the text written
// beside the file and moved into place.
pub fn keep_private(under: &Path, file: &Path, text: &str) -> Result<(), KeepError> {
    keep_folders(under, file)
        .map_err(|(folder, error)| KeepError::Folder(folder.to_path_buf(), error))?;
    if holds(file, text)? {
        return Ok(());
    }
    replace(file, Permissions::from_mode(PRIVATE_FILE), text)
        .map_err(|error| KeepError::Unwritten(file.to_path_buf(), error))
}

// A failure is given with the folder it was at.
pub(crate) fn keep_folders<'a>(under: &Path, file: &'a Path) -> Result<(), (&'a Path, Error)> {
    let folders: Vec<&Path> = file
        .ancestors()
        .skip(1)
        .take_while(|folder| folder.starts_with(under))
        .collect();
    for folder in folders.into_iter().rev() {
        keep_folder(folder).map_err(|error| (folder, error))?;
    }
    Ok(())
}

fn keep_folder(folder: &Path) -> IoResult<()> {
    match std::fs::metadata(folder) {
        Ok(about) if about.is_dir() => keep_permissions(folder, &about, PRIVATE_FOLDER),
        Ok(_) => Err(ErrorKind::NotADirectory.into()),
        Err(error) if error.kind() == ErrorKind::NotFound => DirBuilder::new()
            .recursive(true)
            .mode(PRIVATE_FOLDER)
            .create(folder),
        Err(error) => Err(error),
    }
}

// Only a plain file of the right length is opened: opening a pipe
// waits until something writes into it.
fn holds(file: &Path, text: &str) -> Result<bool, KeepError> {
    let unread = |error| KeepError::Unread(file.to_path_buf(), error);
    let about = match std::fs::metadata(file) {
        Ok(about) => about,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(unread(error)),
    };
    if !about.is_file() || usize::try_from(about.len()) != Ok(text.len()) {
        return Ok(false);
    }
    keep_permissions(file, &about, PRIVATE_FILE)
        .map_err(|error| KeepError::NotPrivate(file.to_path_buf(), error))?;
    Ok(std::fs::read(file).map_err(unread)? == text.as_bytes())
}

fn keep_permissions(path: &Path, about: &Metadata, wanted: u32) -> IoResult<()> {
    if about.permissions().mode() & PERMISSIONS == wanted {
        return Ok(());
    }
    std::fs::set_permissions(path, Permissions::from_mode(wanted))
}
