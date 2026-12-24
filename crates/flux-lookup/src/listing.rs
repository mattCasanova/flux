use std::fs::{self, DirEntry};
use std::io::{Error, ErrorKind};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::FileTypeExt as _;
use std::path::Path;

use flux_complete::{Candidate, Found, Kind, Look};
use thiserror::Error;

use crate::constants::MOST_ENTRIES;

// What a folder holds, in no order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub found: Found,
    // How many have names no line can hold.
    pub left_out: usize,
}

// Why there is no listing. It names no folder, so whoever is told may say it
// in the log as it is.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum Unlisted {
    #[error("there is no such folder")]
    Gone,
    #[error("it is no folder")]
    NotAFolder,
    #[error("the folder cannot be read: {0}")]
    System(ErrorKind),
}

// It waits on the disk for as long as the disk takes, which for a network's may
// be for ever.
pub fn list(folder: &Path) -> Result<Listing, Unlisted> {
    // Asked first: opening a pipe might wait until something writes into it.
    if !fs::metadata(folder)?.is_dir() {
        return Err(Unlisted::NotAFolder);
    }
    let mut candidates = Vec::new();
    let mut left_out = 0;
    let mut is_cut = false;
    for (count, entry) in fs::read_dir(folder)?.enumerate() {
        let entry = entry?;
        if count == MOST_ENTRIES {
            is_cut = true;
            break;
        }
        match Candidate::of(entry.file_name().as_bytes(), kind(&entry)) {
            Some(candidate) => candidates.push(candidate),
            None => left_out += 1,
        }
    }
    Ok(Listing {
        found: Found {
            look: Look::Folder(folder.to_path_buf()),
            candidates,
            is_cut,
        },
        left_out,
    })
}

impl From<Error> for Unlisted {
    fn from(error: Error) -> Self {
        match error.kind() {
            ErrorKind::NotFound => Self::Gone,
            ErrorKind::NotADirectory => Self::NotAFolder,
            kind => Self::System(kind),
        }
    }
}

// Only a link costs another look at the disk, at where it leads.
fn kind(entry: &DirEntry) -> Kind {
    let Ok(kind) = entry.file_type() else {
        return Kind::Other;
    };
    if kind.is_dir() {
        Kind::Folder
    } else if kind.is_symlink() {
        Kind::Link {
            is_to_a_folder: fs::metadata(entry.path()).is_ok_and(|led_to| led_to.is_dir()),
        }
    } else if kind.is_fifo() || kind.is_socket() || kind.is_block_device() || kind.is_char_device()
    {
        Kind::Other
    } else {
        Kind::File
    }
}
