//! Bash shell implementation.

use crate::{InjectionMethod, Shell};
use std::path::{Path, PathBuf};

pub(crate) struct Bash {
    binary: PathBuf,
}

impl Bash {
    pub(crate) const fn new(binary: PathBuf) -> Self {
        Self { binary }
    }
}

impl Shell for Bash {
    fn binary(&self) -> &Path {
        &self.binary
    }

    fn name(&self) -> &'static str {
        "bash"
    }

    fn history(&self) -> crate::history::HistoryFile {
        let path = std::env::var("HISTFILE").map_or_else(
            |_| dirs::home_dir().unwrap().join(".bash_history"),
            PathBuf::from,
        );
        crate::history::HistoryFile::new(path, crate::history::bash)
    }

    fn integration_script(&self) -> &str {
        crate::integration::BASH_INTEGRATION
    }

    fn injection_method(&self) -> InjectionMethod {
        InjectionMethod::RcFile {
            rc_path: dirs::home_dir().unwrap().join(".bashrc"),
            source_line: r"[ -f ~/.config/flux/shell/flux-integration.bash ] && source ~/.config/flux/shell/flux-integration.bash".into(),
        }
    }

    fn rc_files(&self) -> Vec<PathBuf> {
        let home = dirs::home_dir().unwrap();
        vec![home.join(".bash_profile"), home.join(".bashrc")]
    }

    fn spawn_args(&self) -> Vec<String> {
        vec!["--login".into()]
    }
}
