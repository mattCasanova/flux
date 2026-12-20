use std::path::{Path, PathBuf};

use crate::constants::{HOME_TITLE, NO_FOLDER_TITLE, ROOT_TITLE};

// No shell runs in a pane yet: its folder is where one will start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pane {
    folder: Option<PathBuf>,
}

impl Pane {
    #[must_use]
    pub const fn new(folder: Option<PathBuf>) -> Self {
        Self { folder }
    }

    #[must_use]
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    // The old Flux's name for a tab no one has named: its folder's.
    #[must_use]
    pub fn title(&self, home: Option<&Path>) -> String {
        let Some(folder) = self.folder.as_deref() else {
            return NO_FOLDER_TITLE.to_owned();
        };
        if home == Some(folder) {
            return HOME_TITLE.to_owned();
        }
        folder.file_name().map_or_else(
            || ROOT_TITLE.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::Pane;

    const HOME: &str = "/Users/someone";

    fn title(folder: Option<&str>) -> String {
        Pane::new(folder.map(PathBuf::from)).title(Some(Path::new(HOME)))
    }

    #[test]
    fn a_folder_is_called_by_its_last_name() {
        assert_eq!(title(Some("/Users/someone/src/flux")), "flux");
    }

    #[test]
    fn home_is_a_tilde() {
        assert_eq!(title(Some(HOME)), "~");
    }

    #[test]
    fn the_root_is_a_slash() {
        assert_eq!(title(Some("/")), "/");
    }

    #[test]
    fn a_pane_with_no_folder_is_a_shell() {
        assert_eq!(title(None), "shell");
    }

    #[test]
    fn with_no_home_known_home_is_called_by_its_name() {
        let pane = Pane::new(Some(PathBuf::from(HOME)));
        assert_eq!(pane.title(None), "someone");
    }
}
