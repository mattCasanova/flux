//! A typed word read as a path: the folder whose entries are on
//! offer, the part of the word that is kept as typed, and the start
//! of the name to match.

use std::io;
use std::path::{Path, PathBuf};

use super::listing::{Vars, expand_shell_vars};

/// A typed word, read as a path.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Typed {
    /// The folder to list.
    pub(super) folder: PathBuf,
    /// What was typed before the last part of the path, byte for
    /// byte: `~` and variables are not filled in. Empty, or ending
    /// in a slash. An entry taken is written after it.
    pub(super) kept: String,
    /// The start of a name, to match the folder's entries against.
    pub(super) prefix: String,
}

/// Read `word` as typed in the shell's folder `cwd`. `None` when the
/// folder it names is not there: nothing is on offer.
///
/// A word that names a folder in full (`/tmp/sub`, `$TMPDIR`, `~`)
/// is that folder, as if a slash followed it. Otherwise the word is
/// cut after its last slash: before it the folder, after it the
/// start of a name.
///
/// # Errors
///
/// If the word is not a path from the root and the shell's folder is
/// not known.
pub(super) fn read(word: &str, cwd: Option<&Path>, vars: Vars<'_>) -> io::Result<Option<Typed>> {
    if !word.is_empty() && !word.ends_with('/') {
        let whole = place(word, cwd, vars)?;
        if whole.is_dir() {
            return Ok(Some(Typed {
                folder: whole,
                kept: format!("{word}/"),
                prefix: String::new(),
            }));
        }
    }
    let (kept, prefix) = match word
        .rfind('/')
        .and_then(|slash| word.split_at_checked(slash + 1))
    {
        Some(cut) => cut,
        None => ("", word),
    };
    let folder = place(kept, cwd, vars)?;
    Ok(folder.is_dir().then(|| Typed {
        folder,
        kept: kept.to_string(),
        prefix: prefix.to_string(),
    }))
}

/// Where `typed` is on disk: `~` and variables filled in, and a
/// relative path taken from the shell's folder, never from Flux's
/// own.
fn place(typed: &str, cwd: Option<&Path>, vars: Vars<'_>) -> io::Result<PathBuf> {
    let filled = expand_shell_vars(typed, vars);
    let path = Path::new(&filled);
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    let Some(cwd) = cwd else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "the shell has not said what folder it is in, so {typed:?} cannot be looked up; only a path from the root can be completed"
            ),
        ));
    };
    Ok(if filled.is_empty() {
        cwd.to_path_buf()
    } else {
        cwd.join(path)
    })
}
