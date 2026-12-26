use std::env;
use std::path::{Path, PathBuf};

use flux_shell::{Chosen, choose};

use crate::constants::{SEARCH_PATH_VARIABLE, SHELL_VARIABLE};
use crate::shell_sessions::ShellToStart;

// Which shell every pane starts, from the environment Flux was
// started in: read once, as the old Flux did, so that a `SHELL` that
// cannot be used is warned of once, and every pane starts the same.
// `login` is what `[shell] login` says of this system, and so is read
// at the start alone.
pub(crate) fn from_environment(login: bool) -> ShellToStart {
    let named = env::var_os(SHELL_VARIABLE);
    let search: Vec<PathBuf> = env::var_os(SEARCH_PATH_VARIABLE)
        .map_or_else(Vec::new, |folders| env::split_paths(&folders).collect());
    shell_of(choose(named.as_deref(), &search, Path::is_file), login)
}

fn shell_of(chosen: Chosen, login: bool) -> ShellToStart {
    if let Some(why) = &chosen.not_the_named {
        log::warn!("{why}: panes run {}", chosen.program.display());
    }
    log::info!(
        "panes run {} as {}",
        chosen.program.display(),
        if login {
            "a login shell"
        } else {
            "a shell that is not a login shell"
        }
    );
    ShellToStart {
        program: chosen.program,
        login,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use flux_shell::{Chosen, NotNamed};
    use flux_testlog::logged;
    use log::Level;

    use super::shell_of;
    use crate::shell_sessions::ShellToStart;

    #[test]
    fn the_shell_named_is_the_one_every_pane_starts_and_the_log_says_which() {
        for (login, said) in [
            (true, "panes run /bin/dash as a login shell"),
            (
                false,
                "panes run /bin/dash as a shell that is not a login shell",
            ),
        ] {
            let chosen = Chosen {
                program: PathBuf::from("/bin/dash"),
                not_the_named: None,
            };
            let (shell, lines) = logged(|| shell_of(chosen, login));
            assert_eq!(
                shell,
                ShellToStart {
                    program: PathBuf::from("/bin/dash"),
                    login,
                }
            );
            assert_eq!(lines, [(Level::Info, said.to_owned())]);
        }
    }

    #[test]
    fn a_shell_that_stands_in_for_the_one_named_is_a_warning_that_says_why() {
        let chosen = Chosen {
            program: PathBuf::from("/bin/zsh"),
            not_the_named: Some(NotNamed::NotThere("/gone/fish".into())),
        };
        let (shell, lines) = logged(|| shell_of(chosen, true));
        assert_eq!(shell.program, PathBuf::from("/bin/zsh"));
        assert_eq!(
            lines,
            [
                (
                    Level::Warn,
                    "SHELL is \"/gone/fish\", which is not there: panes run /bin/zsh".to_owned()
                ),
                (
                    Level::Info,
                    "panes run /bin/zsh as a login shell".to_owned()
                )
            ]
        );
    }
}
