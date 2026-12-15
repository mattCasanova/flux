//! Shell abstraction layer for Flux.
//!
//! All shell-specific logic lives behind the [Shell] trait. The rest
//! of Flux interacts only with this interface. Adding a new shell
//! means implementing the trait — nothing else changes.
//!
//! ## Supported Shells
//!
//! - zsh (default on macOS)
//! - bash
//! - fish

mod bash;
mod fish;
pub mod history;
pub mod integration;
mod zsh;

use std::path::{Path, PathBuf};

/// How to inject the shell integration script on startup.
#[derive(Debug)]
pub enum InjectionMethod {
    /// Source a file in the shell's rc file
    RcFile {
        /// The rc file to add the line to.
        rc_path: PathBuf,
        /// The shell line that sources the integration script if
        /// it is there.
        source_line: String,
    },
    /// Set an environment variable
    EnvVar {
        /// The variable's name.
        key: String,
        /// What to set it to.
        value: String,
    },
}

/// Shell abstraction — all shell-specific behavior behind one interface.
pub trait Shell {
    /// Shell binary path (e.g., "/bin/zsh")
    fn binary(&self) -> &Path;

    /// Shell name for display
    fn name(&self) -> &str;

    /// The shell's own history file, and how to read it. On a
    /// machine with no home folder, and no variable naming the file,
    /// it is a history that is never read: there is no file.
    fn history(&self) -> history::HistoryFile;

    /// Shell integration script content (OSC 133 hooks).
    fn integration_script(&self) -> &str;

    /// How to inject the integration script. `None` on a machine
    /// with no home folder: there is no rc file to add the line to.
    fn injection_method(&self) -> Option<InjectionMethod>;

    /// RC file paths sourced on startup. None on a machine with no
    /// home folder.
    fn rc_files(&self) -> Vec<PathBuf>;

    /// Command-line arguments for spawning.
    fn spawn_args(&self) -> Vec<String>;
}

/// The user's home folder. `None` on a machine that has none, which
/// is written to the log as an error: the caller then does without
/// the file it wanted there, and never looks for it somewhere else.
fn home_dir() -> Option<PathBuf> {
    let home = dirs::home_dir();
    if home.is_none() {
        log::error!(
            "this machine reports no home folder; the shell's files under it are left alone"
        );
    }
    home
}

/// Detect the user's shell and return the appropriate implementation.
#[must_use]
pub fn detect_shell() -> Box<dyn Shell> {
    if let Ok(shell_path) = std::env::var("SHELL") {
        let name = Path::new(&shell_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");

        match name {
            "zsh" => return Box::new(zsh::Zsh::new(PathBuf::from(&shell_path))),
            "bash" => return Box::new(bash::Bash::new(PathBuf::from(&shell_path))),
            "fish" => return Box::new(fish::Fish::new(PathBuf::from(&shell_path))),
            _ => log::warn!("Unknown shell '{name}', falling back to zsh"),
        }
    }

    // Default to zsh on macOS
    Box::new(zsh::Zsh::new(PathBuf::from("/bin/zsh")))
}
