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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{file_in, themes_in};

    #[test]
    fn the_file_and_the_themes_sit_in_the_folder() {
        let folder = PathBuf::from("/Users/someone/.config/flux");
        assert_eq!(
            file_in(&folder),
            PathBuf::from("/Users/someone/.config/flux/config.toml")
        );
        assert_eq!(
            themes_in(&folder),
            PathBuf::from("/Users/someone/.config/flux/themes")
        );
    }
}
