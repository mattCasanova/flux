//! End-to-end check of how a pane's shell is started: which of its
//! start-up files a real shell reads, as a login shell and not.
//!
//! Each shell is run by [`LocalDomain`], as the app runs it, in a
//! home folder made for the test: the files of whoever runs the
//! tests are never read. A shell that is not on the machine is
//! passed over, and so is a machine with no PTY to give.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::LocalDomain;
use crate::domain::{Domain, Pty, SpawnSpec};
use crate::pty::PtyEvent;
use crate::state::TerminalState;
use flux_types::ResolvedTheme;

const OVERALL_TIMEOUT: Duration = Duration::from_secs(15);

/// A home folder for one shell, in which each start-up file named
/// writes its own name to the file `ran` as it is read.
pub(crate) struct Home {
    /// Held so the folder is there while the shell runs.
    _dir: tempfile::TempDir,
    home: PathBuf,
}

impl Home {
    pub(crate) fn with_files(names: &[&str]) -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().to_path_buf();
        let home = Self { _dir: dir, home };
        home.name_when_read(names);
        home
    }

    /// Each of the start-up files `names` says its name when read,
    /// after whatever it holds already.
    fn name_when_read(&self, names: &[&str]) {
        use std::io::Write;
        for name in names {
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.home.join(name))
                .unwrap();
            writeln!(file, "echo {name} >> \"$HOME/ran\"").unwrap();
        }
    }

    /// The home of [`crate::zsh_e2e::hermetic_home`], Flux's
    /// integration loaded through the ZDOTDIR bootstrap, and that
    /// ZDOTDIR.
    pub(crate) fn for_zsh() -> (Self, PathBuf) {
        let (dir, home, zdot) = crate::zsh_e2e::hermetic_home();
        (Self { _dir: dir, home }, zdot)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.home
    }

    /// The start-up files the shell read, in the order it read them.
    fn ran(&self) -> Vec<String> {
        match std::fs::read_to_string(self.path().join("ran")) {
            Ok(ran) => ran.lines().map(str::to_string).collect(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => panic!("the list of files read cannot be read: {e}"),
        }
    }
}

/// False (after saying so) where the shell is not on this machine or
/// no PTY can be opened, as in a sandbox.
pub(crate) fn can_run(shell: &str) -> bool {
    if !Path::new(shell).exists() {
        eprintln!("SKIPPED: no {shell} here");
        return false;
    }
    crate::local_domain::tests::pty_available()
}

/// A pane running `shell` in `home`, a login shell or not, with
/// `env` added to its environment.
pub(crate) fn pane(
    shell: &str,
    login: bool,
    home: &Home,
    env: &[(&str, &Path)],
) -> Box<dyn Pty + Send> {
    let mut all = vec![("HOME".to_string(), home.path().display().to_string())];
    for (key, value) in env {
        all.push(((*key).to_string(), value.display().to_string()));
    }
    let spec = SpawnSpec {
        cwd: Some(home.path().to_path_buf()),
        ..SpawnSpec::default()
    };
    LocalDomain::new(0, PathBuf::from(shell), all)
        .with_login_shell(login)
        .spawn_pane(&spec, 80, 24, Box::new(|| {}))
        .expect("a PTY is available, so the spawn must work")
}

/// Feed what `pty` prints to `seen` until the shell has left, or
/// `until` says to stop. Panics after [`OVERALL_TIMEOUT`].
pub(crate) fn read_until(pty: &dyn Pty, mut seen: impl FnMut(&[u8]) -> bool) {
    let started = Instant::now();
    loop {
        assert!(
            started.elapsed() < OVERALL_TIMEOUT,
            "the shell took too long"
        );
        for event in pty.read_events() {
            match event {
                PtyEvent::Output(bytes) => {
                    if seen(&bytes) {
                        return;
                    }
                }
                PtyEvent::Exited => return,
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Run `shell` in `home`, type `line` at it and then `exit`; what it
/// printed.
fn typed_at(shell: &str, login: bool, home: &Home, line: &str) -> String {
    let mut pty = pane(shell, login, home, &[]);
    pty.write(format!("{line}\nexit\n").as_bytes()).unwrap();
    let mut printed = String::new();
    read_until(pty.as_ref(), |bytes| {
        printed.push_str(&String::from_utf8_lossy(bytes));
        false
    });
    printed
}

/// Run zsh with every start-up file it has, Flux's integration
/// loaded through the ZDOTDIR bootstrap as the app loads it. The
/// files are in the home folder, or in the folder `own` under it,
/// which is then the user's own ZDOTDIR. The files zsh read, in
/// order, and whether the prompt came marked (OSC 133).
fn zsh_start(login: bool, own: Option<&str>) -> Option<(Vec<String>, bool)> {
    const ZSH: &str = "/bin/zsh";
    if !can_run(ZSH) {
        return None;
    }
    let (home, zdot) = Home::for_zsh();
    let (folder, theirs) = match own {
        Some(own) => (format!("{own}/"), home.path().join(own)),
        // (Whoever runs the tests may have a ZDOTDIR of their own,
        // kept by a Flux they run them in: an empty one is none.)
        None => (String::new(), PathBuf::new()),
    };
    std::fs::create_dir_all(home.path().join(&folder)).unwrap();
    let files = [".zshenv", ".zprofile", ".zshrc", ".zlogin"].map(|name| format!("{folder}{name}"));
    home.name_when_read(&files.each_ref().map(String::as_str));
    let env = [
        ("ZDOTDIR", zdot.as_path()),
        ("FLUX_ORIG_ZDOTDIR", theirs.as_path()),
    ];
    let mut pty = pane(ZSH, login, &home, &env);
    let mut state = TerminalState::new(80, 24, 1000, ResolvedTheme::default());
    read_until(pty.as_ref(), |bytes| {
        state.process_bytes(bytes, Instant::now());
        state.tracker_live_prompt().is_some()
    });
    let marked = state.tracker_live_prompt().is_some();
    pty.write(b"exit\r").unwrap();
    read_until(pty.as_ref(), |_| false);
    Some((home.ran(), marked))
}

/// A login zsh reads all four of its files, in zsh's order, the
/// user's own `.zprofile` (where Homebrew's PATH is set) among them;
/// one that is not reads two. Flux's integration is loaded either
/// way: the prompt comes marked.
#[test]
fn a_login_zsh_reads_zprofile_and_zlogin_and_one_that_is_not_does_not() {
    let Some((ran, marked)) = zsh_start(true, None) else {
        return;
    };
    assert_eq!(ran, [".zshenv", ".zprofile", ".zshrc", ".zlogin"]);
    assert!(marked, "the login shell's prompt came unmarked");

    let Some((ran, marked)) = zsh_start(false, None) else {
        return;
    };
    assert_eq!(ran, [".zshenv", ".zshrc"]);
    assert!(marked, "the prompt came unmarked");
}

/// A user who keeps zsh's files in a ZDOTDIR of their own has them
/// read from there, the login files too: Flux's bootstrap hands the
/// folder back before zsh looks for the next file.
#[test]
fn a_login_zsh_reads_its_files_from_the_users_own_zdotdir() {
    let Some((ran, marked)) = zsh_start(true, Some("own")) else {
        return;
    };
    assert_eq!(
        ran,
        ["own/.zshenv", "own/.zprofile", "own/.zshrc", "own/.zlogin"]
    );
    assert!(marked, "the prompt came unmarked");
}

/// A login shell is started under its name with `-` before it, the
/// way every shell knows it is one: bash then reads `.bash_profile`
/// and says it is a login shell, and `sh` reads `.profile`. Started
/// plainly each reads neither.
#[test]
fn a_login_bash_and_sh_read_their_profiles_and_plain_ones_do_not() {
    for (shell, profile, name) in [
        ("/bin/bash", ".bash_profile", "bash"),
        ("/bin/sh", ".profile", "sh"),
    ] {
        if !can_run(shell) {
            continue;
        }
        for login in [true, false] {
            let home = Home::with_files(&[profile]);
            let printed = typed_at(shell, login, &home, "echo \"started as <$0>\"");
            let (ran, arg0): (&[&str], String) = if login {
                (&[profile], format!("<-{name}>"))
            } else {
                (&[], format!("<{shell}>"))
            };
            assert_eq!(home.ran(), ran, "{shell}, login {login}");
            assert!(
                printed.contains(&arg0),
                "{shell}, login {login}: {printed:?}"
            );
        }
    }
}
