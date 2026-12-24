use std::ffi::OsString;
use std::path::PathBuf;

use crate::constants::{CONFIG, DATA, Kind, STATE};
use crate::error::NoFolder;

// Where the person's settings are: `~/.config/<app>`.
pub fn config(app: &str) -> Result<PathBuf, NoFolder> {
    folder(CONFIG, from_environment(CONFIG), app)
}

// Where Flux keeps what it writes for itself, the log first:
// `~/.local/state/<app>`.
pub fn state(app: &str) -> Result<PathBuf, NoFolder> {
    folder(STATE, from_environment(STATE), app)
}

// Where Flux keeps what is the person's and in no other file, the commands
// they ran first: `~/.local/share/<app>`.
pub fn data(app: &str) -> Result<PathBuf, NoFolder> {
    folder(DATA, from_environment(DATA), app)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Environment {
    xdg: Option<OsString>,
    home: Option<PathBuf>,
}

fn from_environment(kind: Kind) -> Environment {
    Environment {
        xdg: std::env::var_os(kind.variable),
        home: std::env::home_dir(),
    }
}

// The XDG layout on macOS too, not ~/Library: it is where terminal
// tools keep their files, and it matches a Linux machine's dotfiles.
// XDG says a relative path in the variable is to be ignored.
fn folder(kind: Kind, environment: Environment, app: &str) -> Result<PathBuf, NoFolder> {
    environment
        .xdg
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| environment.home.map(|home| home.join(kind.under_home)))
        .map(|base| base.join(app))
        .ok_or(NoFolder {
            holds: kind.holds,
            variable: kind.variable,
        })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Environment, folder};
    use crate::constants::{CONFIG, DATA, STATE};
    use crate::error::NoFolder;

    fn at_home() -> Environment {
        Environment {
            xdg: None,
            home: Some(PathBuf::from("/Users/someone")),
        }
    }

    fn with_xdg(xdg: &str) -> Environment {
        Environment {
            xdg: Some(xdg.into()),
            ..at_home()
        }
    }

    #[test]
    fn with_no_variable_set_each_folder_is_under_home() {
        assert_eq!(
            folder(CONFIG, at_home(), "flux"),
            Ok(PathBuf::from("/Users/someone/.config/flux"))
        );
        assert_eq!(
            folder(STATE, at_home(), "flux"),
            Ok(PathBuf::from("/Users/someone/.local/state/flux"))
        );
        assert_eq!(
            folder(DATA, at_home(), "flux"),
            Ok(PathBuf::from("/Users/someone/.local/share/flux"))
        );
    }

    #[test]
    fn the_variable_moves_the_folder_when_it_is_a_whole_path() {
        assert_eq!(
            folder(CONFIG, with_xdg("/elsewhere"), "flux"),
            Ok(PathBuf::from("/elsewhere/flux"))
        );
        assert_eq!(
            folder(STATE, with_xdg("/var/state"), "flux"),
            Ok(PathBuf::from("/var/state/flux"))
        );
    }

    #[test]
    fn a_relative_or_empty_variable_is_ignored() {
        for ignored in ["relative", ""] {
            assert_eq!(
                folder(CONFIG, with_xdg(ignored), "flux"),
                Ok(PathBuf::from("/Users/someone/.config/flux")),
                "{ignored:?}"
            );
        }
    }

    #[test]
    fn the_variable_alone_is_enough_with_no_home() {
        let no_home = Environment {
            xdg: Some("/var/state".into()),
            home: None,
        };
        assert_eq!(
            folder(STATE, no_home, "flux"),
            Ok(PathBuf::from("/var/state/flux"))
        );
    }

    #[test]
    fn with_no_home_and_no_variable_there_is_no_folder_and_the_error_says_which() {
        assert_eq!(
            folder(CONFIG, Environment::default(), "flux"),
            Err(NoFolder {
                holds: "settings",
                variable: "XDG_CONFIG_HOME",
            })
        );
        assert_eq!(
            folder(STATE, Environment::default(), "flux"),
            Err(NoFolder {
                holds: "state",
                variable: "XDG_STATE_HOME",
            })
        );
        assert_eq!(
            folder(DATA, Environment::default(), "flux"),
            Err(NoFolder {
                holds: "data",
                variable: "XDG_DATA_HOME",
            })
        );
    }

    #[test]
    fn the_folder_is_named_for_the_app() {
        assert_eq!(
            folder(CONFIG, at_home(), "other"),
            Ok(PathBuf::from("/Users/someone/.config/other"))
        );
    }
}
