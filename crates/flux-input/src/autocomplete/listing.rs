//! What a folder holds, as candidates, and what a variable holds.

use std::fs;
use std::io;
use std::path::Path;

use super::{Candidate, CandidateKind};

/// What a variable holds, by its name; `None` for one that is not
/// set.
pub(super) type Vars<'a> = &'a dyn Fn(&str) -> Option<String>;

/// What the variable `name` holds in Flux's own environment. That
/// is the one the shell was started with, not the shell's: a
/// variable set or changed in the shell since is not known here.
pub(super) fn from_env(name: &str) -> Option<String> {
    match std::env::var(name) {
        Ok(value) => Some(value),
        Err(std::env::VarError::NotPresent) => None,
        Err(std::env::VarError::NotUnicode(_)) => {
            log::warn!("${name} does not hold text, so it is left as typed");
            None
        }
    }
}

/// The most entries of one folder that are read. A folder with
/// more is cut there: reading and sorting it whole is done on the
/// thread that takes the keys, and a folder of a hundred thousand
/// would hold them up.
pub(super) const MOST_ENTRIES: usize = 10_000;

/// List `folder`'s entries, sorted: directories first, then files,
/// then symlinks — alphabetical within each group. Names that start
/// with a dot are listed with the rest: which of them are offered is
/// for the filter to say (`Autocomplete::recompute_visible`). `.` and
/// `..` are never listed: `read_dir` leaves them out. `dirs_only`
/// keeps folders and links to folders, and gives those links a
/// slash as it does folders.
///
/// Not listed, and said once in the log: a name with a line break or
/// another control character, or one that is not text (no line that
/// could be typed names it); and what a folder holds past
/// [`MOST_ENTRIES`].
pub(super) fn list_directory(folder: &Path, dirs_only: bool) -> io::Result<Vec<Candidate>> {
    let mut candidates = Vec::new();
    let mut left_out = 0_usize;
    for (read, entry) in fs::read_dir(folder)?.enumerate() {
        if read == MOST_ENTRIES {
            log::info!(
                "{} holds more than {MOST_ENTRIES} entries; only the first {MOST_ENTRIES} read are offered",
                folder.display()
            );
            break;
        }
        let entry = entry?;
        let Some(name) = typeable(&entry.file_name()) else {
            left_out += 1;
            continue;
        };
        let (kind, to_folder) = kind_of(&entry);
        if dirs_only && !to_folder {
            continue;
        }
        // A link to a folder has a slash only for a command that
        // takes folders alone: after another (`rm`, `cp -R`) the
        // slash would name the folder it leads to, not the link.
        let slash = kind == CandidateKind::Directory || (to_folder && dirs_only);
        candidates.push(Candidate { name, kind, slash });
    }
    if left_out > 0 {
        log::info!(
            "{left_out} names with control characters, or that are not text, were left out of {}",
            folder.display()
        );
    }
    candidates.sort_by(|a, b| {
        let rank = |k: CandidateKind| match k {
            CandidateKind::Directory => 0,
            CandidateKind::File => 1,
            CandidateKind::Symlink => 2,
            // The listing made above holds no branch.
            CandidateKind::Other | CandidateKind::Branch { .. } => 3,
        };
        rank(a.kind)
            .cmp(&rank(b.kind))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(candidates)
}

/// `name` if it can be typed and shown: text, with no control
/// character in it.
pub(super) fn typeable(name: &std::ffi::OsStr) -> Option<String> {
    let name = name.to_str()?;
    (!name.chars().any(char::is_control)).then(|| name.to_string())
}

/// The user's home folder, which `~` stands for. `None`, and said in
/// the log, if it cannot be found.
pub(super) fn home() -> Option<std::path::PathBuf> {
    let home = dirs::home_dir();
    if home.is_none() {
        log::warn!("this user has no home folder that can be found; `~` is not completed");
    }
    home
}

/// What `entry` is, and whether it is a folder or a link to one. A
/// folder is known from the listing; a link costs a look at the
/// disk to see where it leads, and the rest one to tell a file from
/// a socket or a device.
fn kind_of(entry: &fs::DirEntry) -> (CandidateKind, bool) {
    match entry.file_type().ok() {
        Some(kind) if kind.is_dir() => (CandidateKind::Directory, true),
        Some(kind) if kind.is_symlink() => {
            let to_folder = fs::metadata(entry.path()).is_ok_and(|target| target.is_dir());
            (CandidateKind::Symlink, to_folder)
        }
        // Neither: a file, or a socket, a device and the like. The
        // listing does not tell those apart on every system.
        Some(_) if entry.metadata().is_ok_and(|found| found.is_file()) => {
            (CandidateKind::File, false)
        }
        Some(_) | None => (CandidateKind::Other, false),
    }
}
