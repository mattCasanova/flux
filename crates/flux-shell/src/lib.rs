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
mod choose;
mod fish;
pub mod history;
pub mod integration;
mod named;
mod plain;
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

/// The history file of a shell that lets `HISTFILE` name it: the
/// file named, or the one called `usual` in the home folder.
fn histfile_or(usual: &str) -> Option<PathBuf> {
    named::path_or(std::env::var_os("HISTFILE"), || {
        Some(home_dir()?.join(usual))
    })
}

/// The files called `names` in the home folder, in that order. None
/// on a machine with no home folder.
fn in_home(names: &[&str]) -> Vec<PathBuf> {
    let Some(home) = home_dir() else {
        return Vec::new();
    };
    names.iter().map(|name| home.join(name)).collect()
}

/// Detect the user's shell and return the appropriate implementation.
#[must_use]
pub fn detect_shell() -> Box<dyn Shell> {
    let named = std::env::var_os("SHELL");
    choose::shell_for(
        named
            .as_ref()
            .map(|shell| shell.to_string_lossy())
            .as_deref(),
        std::env::var_os("PATH").as_deref(),
        &|program| program.is_file(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_testlog::logged;

    /// The shell called `name`, which Flux knows.
    fn known(name: &str) -> Box<dyn Shell> {
        choose::known(name)
    }

    /// The machines the tests run on have a home folder.
    #[test]
    fn the_home_folder_is_the_one_the_system_names_and_nothing_is_logged() {
        let (home, log) = logged(home_dir);
        assert!(home.is_some(), "this machine has no home folder");
        assert_eq!(home, dirs::home_dir());
        assert!(log.is_empty(), "{log:?}");
    }

    /// What each shell is started with and the files it reads, for
    /// a machine with a home folder: (the shell, its arguments, its
    /// rc files under the home folder, the one Flux's line goes in).
    #[test]
    fn each_shell_is_started_as_a_login_shell_and_reads_its_own_rc_files() {
        let home = dirs::home_dir().expect("this machine has a home folder");
        let zsh_files = [".zshenv", ".zprofile", ".zshrc", ".zlogin"];
        let cases: [(&str, &[&str], &[&str], &str); 2] = [
            ("zsh", &["--login", "--interactive"], &zsh_files, ".zshrc"),
            (
                "bash",
                &["--login"],
                &[".bash_profile", ".bashrc"],
                ".bashrc",
            ),
        ];
        for (name, args, files, rc) in cases {
            let shell = known(name);
            assert_eq!(shell.spawn_args(), args, "{name}");
            let files: Vec<PathBuf> = files.iter().map(|file| home.join(file)).collect();
            assert_eq!(shell.rc_files(), files, "{name}");
            let Some(InjectionMethod::RcFile {
                rc_path,
                source_line,
            }) = shell.injection_method()
            else {
                panic!("{name}: no rc file to add the line to");
            };
            assert_eq!(rc_path, home.join(rc), "{name}");
            let script = format!("~/.config/flux/shell/flux-integration.{name}");
            assert_eq!(source_line, format!("[ -f {script} ] && source {script}"));
        }
    }

    /// zsh and bash keep their history in the file `HISTFILE` names,
    /// or with none named, each in its own file in the home folder.
    #[test]
    fn zsh_and_bash_history_is_where_histfile_says_or_in_the_home_folder() {
        let named = std::env::var_os("HISTFILE").filter(|named| !named.is_empty());
        for (name, usual) in [("zsh", ".zsh_history"), ("bash", ".bash_history")] {
            let expected = match &named {
                Some(named) => PathBuf::from(named),
                None => dirs::home_dir()
                    .expect("this machine has a home folder")
                    .join(usual),
            };
            assert_eq!(known(name).history().path(), expected, "{name}");
        }
    }

    /// fish has one config file, `fish/config.fish`; Flux's line
    /// goes in it.
    #[test]
    fn fish_is_started_as_a_login_shell_and_reads_its_one_config_file() {
        let fish = known("fish");
        assert_eq!(fish.spawn_args(), ["--login", "--interactive"]);
        let files = fish.rc_files();
        let [config] = files.as_slice() else {
            panic!("one config file, not {files:?}");
        };
        assert!(config.is_absolute(), "{config:?}");
        assert!(config.ends_with("fish/config.fish"), "{config:?}");
        let Some(InjectionMethod::RcFile {
            rc_path,
            source_line,
        }) = fish.injection_method()
        else {
            panic!("no config file to add the line to");
        };
        assert_eq!(&rc_path, config);
        let script = "~/.config/flux/shell/flux-integration.fish";
        assert_eq!(
            source_line,
            format!("test -f {script}; and source {script}")
        );
    }

    /// fish looks for its config under `XDG_CONFIG_HOME`, or under
    /// `~/.config` with none named, on every system: not where macOS
    /// keeps an app's files.
    #[test]
    fn fish_config_is_under_dot_config_on_every_system() {
        let named = std::env::var_os("XDG_CONFIG_HOME").filter(|named| !named.is_empty());
        let config = match named {
            Some(named) => PathBuf::from(named),
            None => dirs::home_dir()
                .expect("this machine has a home folder")
                .join(".config"),
        };
        assert_eq!(known("fish").rc_files(), [config.join("fish/config.fish")]);
    }

    /// The folder `XDG_CONFIG_HOME` names is used as it is; unset
    /// or empty, it is `~/.config`.
    #[test]
    fn fish_config_follows_xdg_config_home() {
        let usual = dirs::home_dir()
            .expect("this machine has a home folder")
            .join(".config/fish/config.fish");
        let under = |named: Option<&str>| fish::config_file_under(named.map(Into::into));
        assert_eq!(
            under(Some("/data/cfg")),
            Some(PathBuf::from("/data/cfg/fish/config.fish"))
        );
        assert_eq!(under(None), Some(usual.clone()));
        assert_eq!(under(Some("")), Some(usual));
    }

    /// Each shell is given its own script, and each script marks the
    /// prompt (OSC 133) in that shell's own words.
    #[test]
    fn each_shell_is_given_its_own_integration_script() {
        let cases = [
            ("zsh", integration::ZSH_INTEGRATION, "precmd_functions"),
            ("bash", integration::BASH_INTEGRATION, "PROMPT_COMMAND"),
            (
                "fish",
                integration::FISH_INTEGRATION,
                "--on-event fish_preexec",
            ),
        ];
        for (name, script, its_own_words) in cases {
            let shell = known(name);
            assert_eq!(shell.integration_script(), script, "{name}");
            assert!(script.contains("133;"), "{name} marks no prompt");
            assert!(script.contains(its_own_words), "{name}: {its_own_words}");
        }
    }
}
