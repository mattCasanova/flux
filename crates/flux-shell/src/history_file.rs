use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::constants::ZSH_HISTORY;
use crate::kind::Kind;

// Where a shell keeps the commands it ran, by the old Flux's rule: the file
// `HISTFILE` names (`named`), or its usual one in the home folder. An empty
// value names none, and one not named from the root is in whatever folder a
// shell is in, which is not known. None for a shell Flux has no script for: no command of
// its is known, and no box is over it.
//
// Only what is exported is known here. One that a person's own startup files
// set is the shell's alone, as is `/etc/zshrc`'s on a Mac, which is under
// `ZDOTDIR` where there is one.
#[must_use]
pub fn history_file(program: &Path, named: Option<&OsStr>, home: Option<&Path>) -> Option<PathBuf> {
    match Kind::of(program) {
        Kind::Zsh => match named.filter(|named| !named.is_empty()) {
            Some(named) => Some(PathBuf::from(named)).filter(|file| file.is_absolute()),
            None => home.map(|home| home.join(ZSH_HISTORY)),
        },
        // The lookup still reads a shell's file as zsh wrote it.
        Kind::Fish | Kind::Bash | Kind::Plain => None,
    }
}
