use std::fs::{DirBuilder, File, OpenOptions, TryLockError};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

use flux_mux::Layout;

use crate::constants::{BAD, LAST, LOADING, LOCK, MOST_BYTES, PRIVATE_FILE, PRIVATE_FOLDER};
use crate::error::{NotRestored, NotSaved, Unclaimed, Unread};
use crate::text::{from_text, to_text};

// The claim on the saved session, held while this Flux runs, ported
// from the old Flux's. Its rules are there because the want of each
// lost someone's tabs once:
//
// - One owner. The Flux that holds the lock on `owner.lock` owns the
//   session. The system drops the lock when that process ends, however
//   it ends, so a claim never outlives its owner. A second Flux keeps
//   none for as long as it runs: taking it over later would let a
//   window opened for a moment write over, or on closing remove, the
//   tabs a person means to come back to.
// - A layout that cannot be used is set aside as `last.toml.bad`. So is
//   one Flux died loading: it is under `last.toml.loading` until Flux
//   has drawn a frame with it, so a layout Flux cannot survive is met
//   only once.
#[derive(Debug)]
pub struct Session {
    // The state folder, which the session's own folder is in: every
    // folder from here down is kept from others at each save.
    under: PathBuf,
    folder: PathBuf,
    #[expect(dead_code, reason = "held for its lock, which is the claim")]
    lock: File,
}

impl Session {
    // None where another Flux that is running holds it.
    pub fn claim(under: &Path, folder: &Path) -> Result<Option<Self>, Unclaimed> {
        DirBuilder::new()
            .recursive(true)
            .mode(PRIVATE_FOLDER)
            .create(folder)
            .map_err(|error| Unclaimed::Folder(folder.to_path_buf(), error))?;
        let path = folder.join(LOCK);
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(PRIVATE_FILE)
            .open(&path)
            .map_err(|error| Unclaimed::Unopened(path.clone(), error))?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self {
                under: under.to_path_buf(),
                folder: folder.to_path_buf(),
                lock,
            })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(Unclaimed::Unlocked(path, error)),
        }
    }

    fn last(&self) -> PathBuf {
        self.folder.join(LAST)
    }

    fn loading(&self) -> PathBuf {
        self.folder.join(LOADING)
    }

    fn bad(&self) -> PathBuf {
        self.folder.join(BAD)
    }

    // The saved layout, where there is one, moved aside while Flux
    // loads it: `survived` moves nothing back, the next save writes it
    // anew. One still aside from the last run is one Flux did not
    // survive: it is kept for a look and not tried again, and neither is
    // the copy of it that run may have saved.
    pub fn take(&self) -> Result<Option<Layout>, NotRestored> {
        let loading = self.loading();
        if loading.symlink_metadata().is_ok() {
            self.set_aside(&loading);
            remove(&self.last());
            return Err(NotRestored::DiedLoading);
        }
        match std::fs::rename(self.last(), &loading) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(NotRestored::Unmoved(self.last(), error)),
        }
        let read = read(&loading);
        if read.is_err() {
            self.set_aside(&loading);
        }
        read.map(Some)
    }

    // A frame was drawn with the layout taken: Flux survived it.
    pub fn survived(&self) {
        remove(&self.loading());
    }

    // Over the saved one, written beside it and moved into place, so a
    // crash part of the way leaves no half of a layout. What is there
    // already and the same is left alone.
    pub fn save(&self, layout: &Layout) -> Result<(), NotSaved> {
        let text = to_text(layout)?;
        Ok(flux_file::keep_private(&self.under, &self.last(), &text)?)
    }

    // The last tab closed: there is nothing to come back to.
    pub fn forget(&self) {
        remove(&self.last());
    }

    // Restoring is off: nothing that lists a person's folders stays.
    pub fn forget_all(&self) {
        for file in [self.last(), self.loading(), self.bad()] {
            remove(&file);
        }
    }

    // In place of any older one.
    fn set_aside(&self, file: &Path) {
        if let Err(error) = std::fs::rename(file, self.bad()) {
            log::error!(
                "{} could not be set aside, and is removed: {error}",
                file.display()
            );
            remove(file);
        }
    }
}

// Only a plain file that is not huge is opened: a pipe waits until
// something writes into it.
fn read(file: &Path) -> Result<Layout, NotRestored> {
    let unreadable = |error| NotRestored::Unreadable(file.to_path_buf(), error);
    let about = std::fs::metadata(file).map_err(unreadable)?;
    if !about.is_file() {
        return Err(NotRestored::NotAFile(file.to_path_buf()));
    }
    // A length no `usize` holds is past the limit, as the largest is.
    let bytes = usize::try_from(about.len()).unwrap_or(usize::MAX);
    if bytes > MOST_BYTES {
        return Err(Unread::TooLong { bytes }.into());
    }
    let text = std::fs::read_to_string(file).map_err(unreadable)?;
    Ok(from_text(&text)?)
}

fn remove(file: &Path) {
    match std::fs::remove_file(file) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => log::error!("{} could not be removed: {error}", file.display()),
    }
}
