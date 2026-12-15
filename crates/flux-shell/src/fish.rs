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
                |_| dirs::home_dir().unwrap().join(".local/share"),
                PathBuf::from,
            )
            .join("fish/fish_history");
        crate::history::HistoryFile::new(path, crate::history::fish)
    }

    fn integration_script(&self) -> &str {
        crate::integration::FISH_INTEGRATION
    }

    fn injection_method(&self) -> InjectionMethod {
        InjectionMethod::RcFile {
            rc_path: dirs::config_dir()
                .unwrap_or_else(|| dirs::home_dir().unwrap().join(".config"))
                .join("fish/config.fish"),
            source_line: "test -f ~/.config/flux/shell/flux-integration.fish; and source ~/.config/flux/shell/flux-integration.fish".into(),
        }
    }

    fn rc_files(&self) -> Vec<PathBuf> {
        vec![
            dirs::config_dir()
                .unwrap_or_else(|| dirs::home_dir().unwrap().join(".config"))
                .join("fish/config.fish"),
        ]
    }

    fn spawn_args(&self) -> Vec<String> {
        vec!["--login".into(), "--interactive".into()]
    }
}
