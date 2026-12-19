use std::ffi::OsString;
use std::path::PathBuf;

use crate::constants::STATE_UNDER_HOME;

// The XDG layout on macOS too, not ~/Library: it is where terminal
// tools keep their files, and it matches a Linux machine's dotfiles.
// XDG says a relative path in the variable is to be ignored.
pub(crate) fn state_dir(
    xdg_state_home: Option<OsString>,
    home: Option<PathBuf>,
    folder: &str,
) -> Option<PathBuf> {
    let base = xdg_state_home
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| home.map(|home| home.join(STATE_UNDER_HOME)))?;
    Some(base.join(folder))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::state_dir;

    #[test]
    fn with_no_xdg_state_home_the_state_is_under_home() {
        let dir = state_dir(None, Some(PathBuf::from("/Users/someone")), "flux");
        assert_eq!(dir, Some(PathBuf::from("/Users/someone/.local/state/flux")));
    }

    #[test]
    fn xdg_state_home_wins_over_home() {
        let dir = state_dir(
            Some("/var/state".into()),
            Some(PathBuf::from("/home/someone")),
            "flux",
        );
        assert_eq!(dir, Some(PathBuf::from("/var/state/flux")));
    }

    #[test]
    fn a_relative_or_empty_xdg_state_home_is_ignored() {
        let home = Some(PathBuf::from("/home/someone"));
        let under_home = Some(PathBuf::from("/home/someone/.local/state/flux"));
        assert_eq!(
            state_dir(Some("state".into()), home.clone(), "flux"),
            under_home
        );
        assert_eq!(
            state_dir(Some(String::new().into()), home, "flux"),
            under_home
        );
    }

    #[test]
    fn no_home_and_no_xdg_state_home_is_no_folder() {
        assert_eq!(state_dir(None, None, "flux"), None);
    }
}
