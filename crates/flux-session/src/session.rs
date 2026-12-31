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
    // loads it, and moved back by `survived`. One still aside from the
    // last run is one Flux did not survive: it is kept for a look and
    // not tried again, and neither is the copy of it that run may have
    // saved. Only a plain file is moved aside: what else has the name is
    // set aside at once, so nothing that cannot be removed again is ever
    // left as the mark.
    pub fn take(&self) -> Result<Option<Layout>, NotRestored> {
        let (last, loading) = (self.last(), self.loading());
        if loading.symlink_metadata().is_ok() {
            self.set_aside(&loading);
            if loading.symlink_metadata().is_ok() {
                // Not a mark of Flux's own making. What this run saves is
                // left alone: it is not the layout's fault.
                return Err(NotRestored::InTheWay(loading));
            }
            discard(&last);
            return Err(NotRestored::DiedLoading);
        }
        match last.symlink_metadata() {
            Ok(about) if about.is_file() => {}
            Ok(_) => {
                self.set_aside(&last);
                return Err(NotRestored::NotAFile(last));
            }
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(NotRestored::Unreadable(last, error)),
        }
        std::fs::rename(&last, &loading)
            .map_err(|error| NotRestored::Unmoved(last.clone(), error))?;
        let read = read(&loading);
        if read.is_err() {
            self.set_aside(&loading);
        }
        read.map(Some)
    }

    // Flux survived the layout it took, which goes back under its name
    // in one step: at no moment does no file hold the tabs. Where a save
    // has been made since, that is the layout, and the mark is removed.
    pub fn survived(&self) {
        let (last, loading) = (self.last(), self.loading());
        if last.symlink_metadata().is_ok() {
            return discard(&loading);
        }
        match std::fs::rename(&loading, &last) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => log::error!(
                "{} could not be moved back to {}: {error}",
                loading.display(),
                last.display()
            ),
        }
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
        discard(&self.last());
    }

    // Restoring is off: nothing that lists a person's folders stays.
    pub fn forget_all(&self) {
        for file in [self.last(), self.loading(), self.bad()] {
            discard(&file);
        }
    }

    // In place of any older one, which is removed where it is in the way.
    fn set_aside(&self, file: &Path) {
        let bad = self.bad();
        if std::fs::rename(file, &bad).is_ok() {
            return;
        }
        discard(&bad);
        if let Err(error) = std::fs::rename(file, &bad) {
            log::error!(
                "{} could not be set aside, and is removed: {error}",
                file.display()
            );
            discard(file);
        }
    }
}

// Only a file that is not huge is opened.
fn read(file: &Path) -> Result<Layout, NotRestored> {
    let unreadable = |error| NotRestored::Unreadable(file.to_path_buf(), error);
    let about = std::fs::symlink_metadata(file).map_err(unreadable)?;
    // A length no `usize` holds is past the limit, as the largest is.
    let bytes = usize::try_from(about.len()).unwrap_or(usize::MAX);
    if bytes > MOST_BYTES {
        return Err(Unread::TooLong { bytes }.into());
    }
    let text = std::fs::read_to_string(file).map_err(unreadable)?;
    Ok(from_text(&text)?)
}

// A file, or a folder with nothing in it: Flux made neither a folder nor
// anything inside one here, so what a folder holds is not Flux's to
// remove, and the log says it stays.
fn discard(path: &Path) {
    let is_a_folder = path.symlink_metadata().is_ok_and(|about| about.is_dir());
    let removed = if is_a_folder {
        std::fs::remove_dir(path)
    } else {
        std::fs::remove_file(path)
    };
    match removed {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => log::error!("{} could not be removed: {error}", path.display()),
    }
}
