//! A plain shell: one Flux has no integration for.
//!
//! Any program `SHELL` names that is not zsh, bash or fish (dash,
//! nu, ksh), and the `/bin/sh` run when there is nothing else. Flux
//! has no script for it and reads no history of it, and the shell
//! marks no prompt: its pane is a plain terminal, where every key
//! goes to the shell.

use crate::{InjectionMethod, Shell};
use std::path::{Path, PathBuf};

pub(crate) struct Plain {
    binary: PathBuf,
    name: String,
}

impl Plain {
    /// The program `binary`, shown under `name`.
    pub(crate) fn new(binary: PathBuf, name: &str) -> Self {
        Self {
            binary,
            name: name.to_string(),
        }
    }
}

impl Shell for Plain {
    fn binary(&self) -> &Path {
        &self.binary
    }

    fn name(&self) -> &str {
        &self.name
    }

    /// No file: which one the shell writes, if any, is not known.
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
