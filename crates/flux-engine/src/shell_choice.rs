use std::env;
use std::ffi::{OsStr, OsString};
use std::os::unix::process::parent_id;
use std::path::{Path, PathBuf};
use std::process;

use flux_account::{Account, Unasked};
use flux_shell::{Chosen, choose};

use crate::constants::{
    DESKTOP_LAUNCHED_VARIABLE, LAUNCHER, ON_A_MAC, SEARCH_PATH_VARIABLE, SHELL_VARIABLE,
};
use crate::shell_sessions::ShellToStart;

// Which shell every pane starts, from the environment Flux was
// started in: read once, as the old Flux did, so that a `SHELL` that
// cannot be used is warned of once, and every pane starts the same.
// `login` is what `[shell] login` says of this system, and so is read
// at the start alone.
//
// Started from the desktop, Flux has the `SHELL` of the login
// session, which `chsh` does not change: the account's own record is
// asked, so a changed shell needs Flux started again and no log out
// (Matt, 2026-12-30). Started from a shell, `SHELL` is that shell's
// to set and is believed.
pub(crate) fn from_environment(login: bool) -> ShellToStart {
    let launched = env::var_os(DESKTOP_LAUNCHED_VARIABLE);
    let started = Started {
        parent: parent_id(),
        own: process::id(),
        launched: launched.as_deref(),
    };
    // It waits on a program, before the window opens and for no longer
    // than the account's own limit.
    let asked = started
        .by_the_desktop(ON_A_MAC)
        .then(|| Account::on_this_system().shell());
    let named = asked
        .and_then(|asked| accounts_shell(asked, Path::is_file))
        .map(OsString::from)
        .or_else(|| env::var_os(SHELL_VARIABLE));
    let search: Vec<PathBuf> = env::var_os(SEARCH_PATH_VARIABLE)
        .map_or_else(Vec::new, |folders| env::split_paths(&folders).collect());
    shell_of(choose(named.as_deref(), &search, Path::is_file), login)
}

struct Started<'a> {
    parent: u32,
    own: u32,
    launched: Option<&'a OsStr>,
}

impl Started<'_> {
    fn by_the_desktop(&self, on_a_mac: bool) -> bool {
        if on_a_mac {
            return self.parent == LAUNCHER;
        }
        let launched = self.launched.and_then(OsStr::to_str);
        launched.and_then(|pid| pid.parse::<u32>().ok()) == Some(self.own)
    }
}

// The shell the account's record names, where it is one to start. Where
// it is not, why is said, and `SHELL` is read as if nothing was asked.
fn accounts_shell<T>(asked: Result<PathBuf, Unasked>, there: T) -> Option<PathBuf>
where
    T: Fn(&Path) -> bool,
{
    match asked {
        Ok(shell) if there(&shell) => {
            log::info!("started from the desktop: the account's shell is read, and SHELL is not");
            Some(shell)
        }
        Ok(shell) => {
            log::warn!(
                "the account's shell is {}, which is not there: SHELL is read",
                shell.display()
            );
            None
        }
        Err(error) => {
            log::warn!(
                "the account's shell is not known, and SHELL is read: {}",
                flux_log::chain(&error)
            );
            None
        }
    }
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
    use std::ffi::OsStr;
    use std::path::{Path, PathBuf};

    use flux_account::{Asked, Unasked};
    use flux_shell::{Chosen, NotNamed};
    use flux_testlog::logged;
    use log::Level;

    use super::{Started, accounts_shell, shell_of};
    use crate::shell_sessions::ShellToStart;

    #[test]
    fn a_mac_started_flux_by_the_desktop_where_its_parent_is_the_launcher() {
        let by = |parent| Started {
            parent,
            own: 700,
            launched: None,
        };
        assert!(by(1).by_the_desktop(true));
        assert!(!by(699).by_the_desktop(true), "a shell started it");
        assert!(!by(1).by_the_desktop(false), "elsewhere that says nothing");
    }

    #[test]
    fn elsewhere_the_desktop_started_flux_where_it_names_fluxs_own_process() {
        let named = |launched: Option<&'static str>| Started {
            parent: 699,
            own: 700,
            launched: launched.map(OsStr::new),
        };
        assert!(named(Some("700")).by_the_desktop(false));
        for other in [None, Some("699"), Some(""), Some("-700"), Some("700 ")] {
            let started = named(other);
            assert!(!started.by_the_desktop(false), "{other:?}");
        }
        assert!(!named(Some("700")).by_the_desktop(true), "a Mac sets none");
    }

    #[test]
    fn the_accounts_shell_is_taken_where_it_is_there_and_said_why_not_where_it_is_not() {
        let there = |program: &Path| program == Path::new("/bin/dash");
        let (taken, told) = logged(|| accounts_shell(Ok("/bin/dash".into()), there));
        assert_eq!(taken, Some(PathBuf::from("/bin/dash")));
        assert_eq!(told.len(), 1);
        assert_eq!(told.first().map(|(level, _)| *level), Some(Level::Info));

        let (gone, warned) = logged(|| accounts_shell(Ok("/gone/fish".into()), there));
        assert_eq!(gone, None);
        let not_there = "the account's shell is /gone/fish, which is not there: SHELL is read";
        assert_eq!(warned, [(Level::Warn, not_there.to_owned())]);

        let what = Asked::Record;
        let unasked = Err(Unasked::Failed { what, code: 1_i32 });
        let (unknown, why) = logged(|| accounts_shell(unasked, there));
        assert_eq!(unknown, None);
        let not_known = "the account's shell is not known, and SHELL is read: \
                         id -P failed, with exit code 1";
        assert_eq!(why, [(Level::Warn, not_known.to_owned())]);
    }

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
