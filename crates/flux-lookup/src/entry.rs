use std::fmt::{self, Debug, Formatter};
use std::fs::{self, Metadata};
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::time::UNIX_EPOCH;

use crate::constants::MOST_COUNTED;

// What is at one path, for whoever says it to a person. It is asked of the
// disk once and holds no words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    There {
        what: What,
        // In seconds since 1970. None where the disk does not say, or says a
        // day before then.
        changed: Option<u64>,
        // Who may read, write and run it, as the system holds it.
        mode: u32,
    },
    Gone,
    Unread,
}

#[derive(Clone, PartialEq, Eq)]
pub enum What {
    File { bytes: u64 },
    // How many it holds, counted no further than one past `MOST_COUNTED`.
    // None where it cannot be listed, as one this person may not open.
    Folder { items: Option<usize> },
    // Where it leads, as it is written, and not whether anything is there:
    // that is not followed to another disk. None where it cannot be read.
    Link { to: Option<String> },
    // A socket, a device and the like.
    Other,
}

// A link leads to a file of a person's.
impl Debug for What {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::File { .. } => "File",
            Self::Folder { .. } => "Folder",
            Self::Link { .. } => "Link(hidden)",
            Self::Other => "Other",
        })
    }
}

// It waits on the disk for as long as the disk takes. No path is in the log.
#[must_use]
pub fn look_at(path: &Path) -> Entry {
    match fs::symlink_metadata(path) {
        Ok(meta) => Entry::There {
            what: what(path, &meta),
            changed: changed(&meta),
            mode: meta.permissions().mode(),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => Entry::Gone,
        Err(error) => {
            log::debug!("what a menu's row names cannot be looked at: {error}");
            Entry::Unread
        }
    }
}

fn what(path: &Path, meta: &Metadata) -> What {
    if meta.is_symlink() {
        let to = fs::read_link(path)
            .inspect_err(|error| log::debug!("a link a menu's row names cannot be read: {error}"))
            .ok();
        What::Link {
            to: to.map(|to| to.to_string_lossy().into_owned()),
        }
    } else if meta.is_dir() {
        What::Folder { items: items(path) }
    } else if meta.is_file() {
        What::File { bytes: meta.len() }
    } else {
        What::Other
    }
}

fn items(folder: &Path) -> Option<usize> {
    let entries = fs::read_dir(folder)
        .inspect_err(|error| log::debug!("a folder a menu's row names is not counted: {error}"))
        .ok()?;
    Some(entries.take(MOST_COUNTED + 1).count())
}

fn changed(meta: &Metadata) -> Option<u64> {
    let at = meta.modified().ok()?;
    Some(at.duration_since(UNIX_EPOCH).ok()?.as_secs())
}
