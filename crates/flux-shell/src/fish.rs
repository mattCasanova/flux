//! Fish shell implementation.

use crate::{InjectionMethod, Shell};
use std::path::{Path, PathBuf};

pub(crate) struct Fish {
    binary: PathBuf,
}

impl Fish {
    pub(crate) const fn new(binary: PathBuf) -> Self {
        Self { binary }
    }
}

impl Shell for Fish {
    fn binary(&self) -> &Path {
        &self.binary
    }

    fn name(&self) -> &'static str {
        "fish"
    }

    fn history(&self) -> crate::history::HistoryFile {
        // fish keeps it under ~/.local/share on every system.
        let data = crate::named::path_or(std::env::var_os("XDG_DATA_HOME"), || {
            Some(crate::home_dir()?.join(".local/share"))
        });
        let path = data.map(|data| data.join("fish/fish_history"));
        crate::history::HistoryFile::at(path, crate::history::fish)
    }

    fn integration_script(&self) -> &str {
        crate::integration::FISH_INTEGRATION
    }

    fn injection_method(&self) -> Option<InjectionMethod> {
        Some(InjectionMethod::RcFile {
            rc_path: config_file()?,
            source_line: "test -f ~/.config/flux/shell/flux-integration.fish; and source ~/.config/flux/shell/flux-integration.fish".into(),
        })
    }

    fn rc_files(&self) -> Vec<PathBuf> {
        config_file().into_iter().collect()
    }

    fn spawn_args(&self) -> Vec<String> {
        vec!["--login".into(), "--interactive".into()]
    }
}

/// fish's own config file, `fish/config.fish` under the folder
/// `XDG_CONFIG_HOME` names, or under `~/.config` when it names none.
/// fish looks there on every system: on macOS too, where an app's
/// files are elsewhere. `None` (and an error in the log) on a
/// machine with no home folder and no folder named.
fn config_file() -> Option<PathBuf> {
    config_file_under(std::env::var_os("XDG_CONFIG_HOME"))
}

/// As [`config_file`], with `named` for the value of
/// `XDG_CONFIG_HOME`.
pub(crate) fn config_file_under(named: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let config = crate::named::path_or(named, || Some(crate::home_dir()?.join(".config")))?;
    Some(config.join("fish/config.fish"))
}
