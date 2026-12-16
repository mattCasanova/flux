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
#[cfg(test)]
mod test_log;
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

/// The shell run when `SHELL` does not name one Flux knows.
const FALLBACK_SHELL: &str = "/bin/zsh";

/// Detect the user's shell and return the appropriate implementation.
#[must_use]
pub fn detect_shell() -> Box<dyn Shell> {
    let named = std::env::var_os("SHELL");
    shell_for(
        named
            .as_ref()
            .map(|shell| shell.to_string_lossy())
            .as_deref(),
    )
}

/// The shell for `named`, the value of `SHELL` if it is set: the
/// program it names, if that is a shell Flux knows. Otherwise
/// [`FALLBACK_SHELL`], with a warning that says what was found.
fn shell_for(named: Option<&str>) -> Box<dyn Shell> {
    let Some(shell_path) = named else {
        log::warn!("SHELL is not set; running {FALLBACK_SHELL}");
        return Box::new(zsh::Zsh::new(PathBuf::from(FALLBACK_SHELL)));
    };
    let name = Path::new(shell_path).file_name().and_then(|n| n.to_str());
    match name {
        Some("zsh") => Box::new(zsh::Zsh::new(PathBuf::from(shell_path))),
        Some("bash") => Box::new(bash::Bash::new(PathBuf::from(shell_path))),
        Some("fish") => Box::new(fish::Fish::new(PathBuf::from(shell_path))),
        _ => {
            log::warn!(
                "SHELL is {shell_path:?}, which is not zsh, bash or fish; running {FALLBACK_SHELL}"
            );
            Box::new(zsh::Zsh::new(PathBuf::from(FALLBACK_SHELL)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_log::{at, logged};

    /// The name and program of the shell chosen for `named`, and
    /// what choosing it wrote to the log as a warning.
    fn chosen(named: Option<&str>) -> (String, PathBuf, Vec<String>) {
        let (shell, log) = logged(|| shell_for(named));
        let warned = at(&log, log::Level::Warn);
        (
            shell.name().to_string(),
            shell.binary().to_path_buf(),
            warned.into_iter().map(str::to_string).collect(),
        )
    }

    #[test]
    fn a_known_shell_is_run_from_where_shell_says_and_nothing_is_logged() {
        for (path, name) in [
            ("/opt/homebrew/bin/zsh", "zsh"),
            ("/usr/local/bin/bash", "bash"),
            ("/usr/bin/fish", "fish"),
        ] {
            let (chosen_name, binary, warned) = chosen(Some(path));
            assert_eq!(chosen_name, name);
            assert_eq!(binary, Path::new(path));
            assert!(warned.is_empty(), "{warned:?}");
        }
    }

    #[test]
    fn with_shell_unset_the_fallback_is_run_and_the_log_says_so() {
        let (name, binary, warned) = chosen(None);
        assert_eq!(name, "zsh");
        assert_eq!(binary, Path::new("/bin/zsh"));
        assert_eq!(warned, ["SHELL is not set; running /bin/zsh"]);
    }

    #[test]
    fn a_shell_flux_does_not_know_falls_back_and_the_log_names_it() {
        for unknown in ["/usr/bin/nu", "", "/"] {
            let (name, binary, warned) = chosen(Some(unknown));
            assert_eq!(name, "zsh");
            assert_eq!(binary, Path::new("/bin/zsh"), "not the unknown program");
            assert_eq!(
                warned,
                [format!(
                    "SHELL is {unknown:?}, which is not zsh, bash or fish; running /bin/zsh"
                )]
            );
        }
    }
}
