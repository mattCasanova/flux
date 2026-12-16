//! A plain `sh`: the shell of last resort.
//!
//! Run only when `SHELL` names no shell Flux knows and there is no
//! zsh to fall back on. Flux knows nothing of which `sh` it is
//! (dash, ash, bash under another name), so it has no script for
//! it and reads no history: the pane is a plain terminal.

use crate::{InjectionMethod, Shell};
use std::path::{Path, PathBuf};

pub(crate) struct Sh {
    binary: PathBuf,
}

impl Sh {
    pub(crate) const fn new(binary: PathBuf) -> Self {
        Self { binary }
    }
}

impl Shell for Sh {
    fn binary(&self) -> &Path {
        &self.binary
    }

    fn name(&self) -> &'static str {
        "sh"
    }

    /// No file: which one an `sh` writes, if any, is not known.
    fn history(&self) -> crate::history::HistoryFile {
        crate::history::HistoryFile::at(None, crate::history::bash)
    }

    fn integration_script(&self) -> &'static str {
        ""
    }

    fn injection_method(&self) -> Option<InjectionMethod> {
        None
    }

    fn rc_files(&self) -> Vec<PathBuf> {
        vec![]
    }

    fn spawn_args(&self) -> Vec<String> {
        vec![]
    }
}
