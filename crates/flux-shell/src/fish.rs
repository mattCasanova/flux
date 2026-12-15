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
        let path = std::env::var("XDG_DATA_HOME")
            .map_or_else(
                |_| Some(crate::home_dir()?.join(".local/share")),
                |data| Some(PathBuf::from(data)),
            )
            .map(|data| data.join("fish/fish_history"));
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

/// fish's own config file: under the system's config folder, or
/// `~/.config` where the system names none. `None` (and an error in
/// the log) on a machine with neither.
fn config_file() -> Option<PathBuf> {
    let config = match dirs::config_dir() {
        Some(config) => config,
        None => crate::home_dir()?.join(".config"),
    };
    Some(config.join("fish/config.fish"))
}
