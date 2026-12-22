use std::path::{Path, PathBuf};

use crate::constants::{FILE, THEMES};

// The same names as the old Flux's, so both read one file. Where the
// folder is, the caller says.
#[must_use]
pub fn file_in(folder: &Path) -> PathBuf {
    folder.join(FILE)
}

#[must_use]
pub fn themes_in(folder: &Path) -> PathBuf {
    folder.join(THEMES)
}
