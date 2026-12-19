//! The doors to the world outside the program: the user's files,
//! the environment, the user's folders, and what the build knew.

use super::{Door, PLATFORM, SESSION};
use crate::known::file;

pub(super) const WRITES: Door = Door {
    needles: &[
        "fs::write",
        "fs::rename",
        "fs::copy",
        "fs::remove_file",
        "fs::remove_dir",
        "fs::remove_dir_all",
        "fs::create_dir",
        "fs::create_dir_all",
        "fs::set_permissions",
        "File::create",
        "File::create_new",
        "File::options",
        "OpenOptions",
        "hard_link",
        "symlink",
        "set_len",
        "UnixListener::bind",
        "tempfile",
        "fs::{",
        "fs::*",
        "fs as",
    ],
    tests_too: false,
    open: &[
        file(
            "crates/flux-config/src/lib.rs",
            "writes the first config file, and a backup of one it cannot read",
        ),
        file(
            "crates/flux-theme/src/edit.rs",
            "changes one value of a TOML file, through a partial file and a rename",
        ),
        file(
            "crates/flux-theme/src/lib.rs",
            "writes a new theme file into the themes folder, and removes one it cannot use",
        ),
        file(
            SESSION,
            "the saved session and its lock, partial and bad files",
        ),
        file(
            "crates/flux-input/src/history.rs",
            "adds a line to Flux's own history file",
        ),
        file("crates/flux-app/src/logging.rs", "the log file of this run"),
        file(
            "crates/flux-app/src/app/initialize.rs",
            "the shell integration script and the `.zshenv` that loads it",
        ),
        file(PLATFORM, "makes Flux's own folders (config, data, state)"),
        file(
            "crates/flux-renderer/src/capture.rs",
            "saves a picture of the frame, when asked",
        ),
    ],
};

/// Rule 5. Files are written, moved and removed in nine files.
#[test]
fn files_are_written_in_the_named_files() {
    WRITES.check("a file is written, moved or removed");
}

pub(super) const ENV: Door = Door {
    needles: &[
        "env::var",
        "env::var_os",
        "env::vars",
        "env::vars_os",
        "env::{",
        "env::*",
        "env as",
    ],
    tests_too: false,
    open: &[
        file(
            "crates/flux-shell/src/lib.rs",
            "`SHELL`: which shell to run, and `PATH`: where one named without a folder is; `HISTFILE`: where zsh and bash keep their history",
        ),
        file(
            "crates/flux-shell/src/fish.rs",
            "`XDG_DATA_HOME`: where fish keeps its history; `XDG_CONFIG_HOME`: where it keeps its startup file",
        ),
        file(
            "crates/flux-app/src/logging.rs",
            "`RUST_LOG`: how much to log",
        ),
        file(
            "crates/flux-app/src/app/initialize.rs",
            "`ZDOTDIR`: handed on to zsh, so the user's own startup files still load",
        ),
        file(
            "crates/flux-input/src/autocomplete/listing.rs",
            "`$NAME` in a path being completed is read from the environment",
        ),
        file(
            "crates/flux-git/src/ask.rs",
            "the names of `GIT_*` variables, each but four taken off git's environment (names only; no value is read)",
        ),
    ],
};

/// Rule 5. The environment is read in six files.
#[test]
fn the_environment_is_read_in_the_named_files() {
    ENV.check("the environment is read");
}

pub(super) const HOME: Door = Door {
    needles: &["dirs::", "env::home_dir"],
    tests_too: false,
    open: &[
        file(PLATFORM, "Flux's own folders: config, data, state, cache"),
        file(
            "crates/flux-shell/src/lib.rs",
            "the home folder, for each shell's history and startup files",
        ),
        file(
            "crates/flux-input/src/autocomplete/listing.rs",
            "`~` in a path being completed",
        ),
        file(
            "crates/flux-app/src/app/links.rs",
            "`~/` in a path printed by a program, to open it",
        ),
        file(
            "crates/flux-app/src/app/display/input_bar.rs",
            "the folder in the prompt is shown with `~` for home",
        ),
        file(
            "crates/flux-app/src/app/sidebar/card.rs",
            "the folder on a tab's card is shown with `~` for home",
        ),
        file(
            "crates/flux-app/src/app/sidebar/facts.rs",
            "a tab in the home folder is titled `~`",
        ),
    ],
};

/// Rule 5. Where the user's folders are is asked in the named files.
#[test]
fn the_users_folders_are_asked_for_in_the_named_files() {
    HOME.check("the user's folders are asked for (`dirs::`)");
}

pub(super) const BUILD_ENV: Door = Door {
    needles: &["env!(", "option_env!("],
    tests_too: false,
    open: &[
        file(
            "crates/flux-app/src/logging.rs",
            "the version and commit, in the first line of the log and in a panic's report",
        ),
        file(
            "crates/flux-app/src/main.rs",
            "the version and commit that `--version` prints",
        ),
        file(
            "crates/flux-app/src/menu.rs",
            "the version in the About box",
        ),
    ],
};

/// Rule 5. What the build knew is read in the named files.
#[test]
fn the_build_environment_is_read_in_the_named_files() {
    BUILD_ENV.check("the build's environment is read (`env!`, `option_env!`)");
}
