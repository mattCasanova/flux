//! Zsh shell implementation.

use crate::{InjectionMethod, Shell};
use std::path::{Path, PathBuf};

pub(crate) struct Zsh {
    binary: PathBuf,
}

impl Zsh {
    pub(crate) const fn new(binary: PathBuf) -> Self {
        Self { binary }
    }
}

impl Shell for Zsh {
    fn binary(&self) -> &Path {
        &self.binary
    }

    fn name(&self) -> &'static str {
        "zsh"
    }

    fn history(&self) -> crate::history::HistoryFile {
        crate::history::HistoryFile::at(crate::histfile_or(".zsh_history"), crate::history::zsh)
    }

    fn integration_script(&self) -> &str {
        crate::integration::ZSH_INTEGRATION
    }

    fn injection_method(&self) -> Option<InjectionMethod> {
        Some(InjectionMethod::RcFile {
            rc_path: crate::home_dir()?.join(".zshrc"),
            source_line: r"[ -f ~/.config/flux/shell/flux-integration.zsh ] && source ~/.config/flux/shell/flux-integration.zsh".into(),
        })
    }

    fn rc_files(&self) -> Vec<PathBuf> {
        crate::in_home(&[".zshenv", ".zprofile", ".zshrc", ".zlogin"])
    }

    fn spawn_args(&self) -> Vec<String> {
        vec!["--login".into(), "--interactive".into()]
    }
}
