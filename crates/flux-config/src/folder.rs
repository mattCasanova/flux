use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::constants::{CONFIG_ENV, CONFIG_UNDER_HOME, FILE, FOLDER, THEMES};

// The same folder as the old Flux's, so both read one file. None when
// there is no home folder to put it in.
#[must_use]
pub fn folder() -> Option<PathBuf> {
    folder_from(std::env::var_os(CONFIG_ENV), std::env::home_dir())
}

#[must_use]
pub fn file_in(folder: &Path) -> PathBuf {
    folder.join(FILE)
}

#[must_use]
pub fn themes_in(folder: &Path) -> PathBuf {
    folder.join(THEMES)
}

// The XDG layout on macOS too, as the log's folder: it is where
// terminal tools keep their settings, and it matches a Linux machine's
// dotfiles. XDG says a relative path in the variable is to be ignored.
fn folder_from(xdg_config_home: Option<OsString>, home: Option<PathBuf>) -> Option<PathBuf> {
    let base = xdg_config_home
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| home.map(|home| home.join(CONFIG_UNDER_HOME)))?;
    Some(base.join(FOLDER))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{file_in, folder_from, themes_in};

    #[test]
    fn the_folder_is_under_the_home_folder() {
        let folder = folder_from(None, Some(PathBuf::from("/Users/someone")));
        assert_eq!(folder, Some(PathBuf::from("/Users/someone/.config/flux")));
    }

    #[test]
    fn xdg_config_home_moves_the_folder_when_it_is_a_whole_path() {
        let home = Some(PathBuf::from("/Users/someone"));
        assert_eq!(
            folder_from(Some("/elsewhere".into()), home.clone()),
            Some(PathBuf::from("/elsewhere/flux"))
        );
        assert_eq!(
            folder_from(Some("relative".into()), home.clone()),
            Some(PathBuf::from("/Users/someone/.config/flux"))
        );
        assert_eq!(
            folder_from(Some(String::new().into()), home),
            Some(PathBuf::from("/Users/someone/.config/flux"))
        );
    }

    #[test]
    fn with_no_home_folder_there_is_no_settings_folder() {
        assert_eq!(folder_from(None, None), None);
    }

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
