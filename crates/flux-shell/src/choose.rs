//! Which shell to run: the one `SHELL` names if it can be run, and
//! what to run in its place if it cannot.

use std::path::{Path, PathBuf};

use crate::{Shell, bash, fish, plain, zsh};

/// The shell run when `SHELL` names none that can be run.
const FALLBACK_SHELL: &str = "/bin/zsh";

/// The shell run when [`FALLBACK_SHELL`] is not on this machine (a
/// Linux with no zsh): every Unix has it.
const LAST_SHELL: &str = "/bin/sh";
/// The shell for `named`, the value of `SHELL` if it is set.
/// `search` is the value of `PATH`, and `there` says whether a
/// program is a file on this machine.
///
/// A value with a slash in it is the program's path. One with none
/// is its name, looked for along `search` and then treated as the
/// path it was found at.
///
/// - zsh, bash or fish, by the file's name: that shell, with Flux's
///   integration, run from that path.
/// - Any other program: run from that path, as a plain shell (see
///   `plain.rs`). It is the user's choice of shell; Flux has no
///   integration for it. A warning says so.
/// - Unset, or naming what is not a file on this machine: the
///   fallback (see [`fallback`]), with a warning that says what was
///   found.
pub(crate) fn shell_for(
    named: Option<&str>,
    search: Option<&std::ffi::OsStr>,
    there: &dyn Fn(&Path) -> bool,
) -> Box<dyn Shell> {
    let Some(shell_path) = named else {
        return fallback("SHELL is not set", there);
    };
    let (binary, lack) = if shell_path.contains('/') {
        let binary = PathBuf::from(shell_path);
        (there(&binary).then_some(binary), "there")
    } else {
        (
            on_search_path(shell_path, search, there),
            "on the search path",
        )
    };
    // (A path with no last part, `/` or `..`, names no program.)
    let chosen = binary.and_then(|binary| {
        let name = binary.file_name()?.to_str()?.to_string();
        Some((binary, name))
    });
    let Some((binary, name)) = chosen else {
        let why = format!("SHELL is {shell_path:?}, which is not {lack}");
        return fallback(&why, there);
    };
    match name.as_str() {
        "zsh" => Box::new(zsh::Zsh::new(binary)),
        "bash" => Box::new(bash::Bash::new(binary)),
        "fish" => Box::new(fish::Fish::new(binary)),
        other => {
            log::warn!(
                "SHELL is \"{}\", which is not zsh, bash or fish; running it as a plain terminal, with no shell integration",
                binary.display()
            );
            Box::new(plain::Plain::new(binary, other))
        }
    }
}

/// The program called `name` in the first folder of `search` (the
/// value of `PATH`) that has a file of that name. A folder with no
/// name stands for the folder Flux was started in, and is passed
/// over: a shell is not taken from wherever that happens to be.
fn on_search_path(
    name: &str,
    search: Option<&std::ffi::OsStr>,
    there: &dyn Fn(&Path) -> bool,
) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    std::env::split_paths(search?)
        .filter(|folder| !folder.as_os_str().is_empty())
        .map(|folder| folder.join(name))
        .find(|program| there(program))
}

/// The shell run for want of a named one: [`FALLBACK_SHELL`] if it
/// is `there`, else [`LAST_SHELL`], which is not looked for (with
/// neither, nothing can be run, and starting the pane says so).
/// One warning says `why` and which was chosen.
fn fallback(why: &str, there: &dyn Fn(&Path) -> bool) -> Box<dyn Shell> {
    if there(Path::new(FALLBACK_SHELL)) {
        log::warn!("{why}; running {FALLBACK_SHELL}");
        Box::new(zsh::Zsh::new(PathBuf::from(FALLBACK_SHELL)))
    } else {
        log::warn!("{why}, and there is no {FALLBACK_SHELL}; running {LAST_SHELL}");
        Box::new(plain::Plain::new(PathBuf::from(LAST_SHELL), "sh"))
    }
}

/// For tests: the shell called `name` (one Flux knows), found on a
/// made-up search path.
#[cfg(test)]
pub(crate) fn known(name: &str) -> Box<dyn Shell> {
    shell_for(Some(name), Some(std::ffi::OsStr::new("/fake/bin")), &|_| {
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_testlog::{at, logged};
    use std::ffi::OsStr;

    /// The name and program of the shell chosen for `named`, and
    /// what choosing it wrote to the log as a warning.
    fn chosen(named: Option<&str>) -> (String, PathBuf, Vec<String>) {
        let (shell, log) = logged(|| shell_for(named, None, &|_| true));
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
        let [line] = warned.as_slice() else {
            panic!("one warning, not {warned:?}");
        };
        assert!(
            line.contains("SHELL") && line.contains("/bin/zsh"),
            "{line}"
        );
    }

    /// The one warning in `log`.
    fn warning(log: &[(log::Level, String)]) -> String {
        let warned = at(log, log::Level::Warn);
        let [line] = warned.as_slice() else {
            panic!("one warning, not {warned:?}");
        };
        (*line).to_string()
    }

    /// True if `shell` is one Flux has nothing for: no script, no rc
    /// file to add a line to, no history file.
    fn is_plain(shell: &dyn Shell) -> bool {
        shell.integration_script().is_empty()
            && shell.injection_method().is_none()
            && shell.rc_files().is_empty()
            && shell.spawn_args().is_empty()
            && shell.history().path() == Path::new("")
    }

    /// A program `SHELL` names that is on this machine and is not
    /// zsh, bash or fish is the user's choice: it is run as named,
    /// as a plain shell under its own name, and one warning says so.
    #[test]
    fn a_shell_flux_does_not_know_is_run_as_named_and_plainly() {
        for (path, name) in [("/usr/bin/nu", "nu"), ("/bin/dash", "dash")] {
            let (shell, log) = logged(|| shell_for(Some(path), None, &|_| true));
            assert_eq!((shell.name(), shell.binary()), (name, Path::new(path)));
            assert!(is_plain(shell.as_ref()), "{path}");
            let line = warning(&log);
            let said = [format!("{path:?}"), "plain terminal".to_string()];
            assert!(said.iter().all(|part| line.contains(part)), "{line}");
        }
        // A shell Flux knows is not a plain one.
        assert!(!is_plain(known("zsh").as_ref()));
    }

    /// A `SHELL` that names a file that is not there, or no file at
    /// all, cannot be run, known shell or not: zsh is run in its
    /// place, and the one warning names what was found and what is
    /// run.
    #[test]
    fn a_shell_that_is_not_there_falls_back_and_the_log_names_it() {
        let only_zsh = |program: &Path| program == Path::new("/bin/zsh");
        for missing in ["/usr/bin/nu", "/opt/zsh", "/gone/fish"] {
            let (shell, log) = logged(|| shell_for(Some(missing), None, &only_zsh));
            assert_eq!(
                (shell.name(), shell.binary()),
                ("zsh", Path::new("/bin/zsh"))
            );
            let line = warning(&log);
            let said = [
                format!("{missing:?}"),
                "is not there".into(),
                "running /bin/zsh".into(),
            ];
            assert!(said.iter().all(|part| line.contains(part)), "{line}");
        }
        // Not the name of a file, whatever is on the machine.
        for no_file in ["", "/", ".."] {
            let (name, binary, warned) = chosen(Some(no_file));
            assert_eq!(
                (name.as_str(), binary.as_path()),
                ("zsh", Path::new("/bin/zsh"))
            );
            assert!(
                warned.len() == 1 && warned[0].contains(&format!("{no_file:?}")),
                "{warned:?}"
            );
        }
    }

    /// A `SHELL` with no slash in it is a name, looked for in the
    /// folders of `PATH` in their order. Found, it is run from there
    /// as if that path had been named; not found, or with no `PATH`,
    /// it is not there, and the fallback is run.
    #[test]
    fn a_bare_shell_name_is_looked_up_on_the_search_path() {
        let path = OsStr::new("/first::/second:/third");
        let there = |program: &Path| {
            ["/second/zsh", "/third/zsh", "/third/nu", "/bin/zsh", "zsh"]
                .iter()
                .any(|file| program == Path::new(file))
        };
        let pick = |named: &str, path: Option<&OsStr>| {
            let (shell, log) = logged(|| shell_for(Some(named), path, &there));
            let warned = at(&log, log::Level::Warn).join("|");
            (
                shell.name().to_string(),
                shell.binary().to_path_buf(),
                warned,
            )
        };
        assert_eq!(
            pick("zsh", Some(path)),
            ("zsh".into(), "/second/zsh".into(), String::new())
        );
        let (name, binary, warned) = pick("nu", Some(path));
        assert_eq!(
            (name.as_str(), binary.as_path()),
            ("nu", Path::new("/third/nu"))
        );
        assert!(
            warned.contains("\"/third/nu\"") && warned.contains("plain terminal"),
            "{warned}"
        );
        // No name is no program, whatever the folders hold.
        let (shell, log) = logged(|| shell_for(Some(""), Some(path), &|_| true));
        assert_eq!(shell.binary(), Path::new("/bin/zsh"));
        assert!(warning(&log).contains("SHELL is \"\", which is not on the search path"));
        for (named, path) in [("bash", Some(path)), ("zsh", None)] {
            let (name, binary, warned) = pick(named, path);
            assert_eq!(
                (name.as_str(), binary.as_path()),
                ("zsh", Path::new("/bin/zsh"))
            );
            let said =
                format!("SHELL is {named:?}, which is not on the search path; running /bin/zsh");
            assert_eq!(warned, said);
        }
    }

    /// On a machine with no zsh (a Linux as installed) the fallback
    /// is `/bin/sh`, a plain shell; the one warning names what was
    /// found, what is missing and what is run.
    #[test]
    fn with_no_zsh_the_fallback_is_sh_and_the_log_says_so() {
        for (named, found) in [
            (None, "SHELL is not set"),
            (Some("/usr/bin/nu"), "\"/usr/bin/nu\", which is not there"),
        ] {
            let (shell, log) = logged(|| shell_for(named, None, &|_| false));
            assert_eq!((shell.name(), shell.binary()), ("sh", Path::new("/bin/sh")));
            assert!(is_plain(shell.as_ref()));
            let line = warning(&log);
            let said = [found, "no /bin/zsh", "running /bin/sh"].map(|part| line.contains(part));
            assert_eq!(said, [true; 3], "{line}");
        }
    }
}
