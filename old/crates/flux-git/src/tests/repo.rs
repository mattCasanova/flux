//! A git repository made for one test in a folder of its own, and
//! git run there as the test's hands. Neither the owner's config nor
//! any folder above the test's own is read: the environment points
//! git's config at nothing, its home at the folder, and stops its
//! search for a repository at the folder. No `GIT_*` variable the
//! test inherits reaches that git, so a hook's `GIT_DIR` cannot
//! point it at a real repository.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::ask::Git;
use crate::calls::Root;

/// The time limit of each git a test runs where the limit is not
/// what it tests: room for a machine busy with other builds, where
/// Flux's five seconds can run out before git has started.
pub(super) const ROOM: Duration = Duration::from_secs(30);

/// A scratch folder holding a repository, `repo`, removed when
/// dropped.
pub(super) struct Repo {
    dir: PathBuf,
    root: PathBuf,
}

impl Repo {
    /// An empty folder, and an empty repository on `main` in it.
    pub(super) fn new(name: &str) -> Self {
        let made = std::env::temp_dir().join(format!("flux-changes-{name}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&made));
        std::fs::create_dir_all(made.join("repo")).unwrap();
        // git prints the root with links resolved (`/private/var` on
        // macOS): so is it here, to compare.
        let dir = made.canonicalize().unwrap();
        let repo = Self {
            root: dir.join("repo"),
            dir,
        };
        repo.git(&["init", "-q", "-b", "main"]);
        repo
    }

    /// The scratch folder, which holds the repository.
    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }

    /// The repository's root.
    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    /// The root as Flux's git finds it, for the calls that take one.
    pub(super) fn git_root(&self) -> Root {
        self.flux_git().root(&self.root).unwrap()
    }

    /// The environment that keeps git to the scratch folder.
    fn isolation(&self) -> Vec<(&'static str, PathBuf)> {
        vec![
            ("HOME", self.dir.clone()),
            ("XDG_CONFIG_HOME", self.dir.join("xdg")),
            ("GIT_CONFIG_GLOBAL", PathBuf::from("/dev/null")),
            ("GIT_CONFIG_SYSTEM", PathBuf::from("/dev/null")),
            ("GIT_CEILING_DIRECTORIES", self.dir.clone()),
        ]
    }

    /// Flux's git, kept to the scratch folder, with [`ROOM`].
    pub(super) fn flux_git(&self) -> Git {
        self.kept_in(Git::with_program(PathBuf::from("git"), ROOM))
    }

    /// Flux's git with another program in place of `git`, kept to the
    /// scratch folder: a script that runs the real git reads no config
    /// of the owner's either.
    pub(super) fn fake_git(&self, script: &str, limit: Duration) -> Git {
        let program = self.dir.join("fake-git");
        let text = format!("#!/bin/sh\n[ -n \"${WARM}\" ] && exit 0\n{script}\n");
        write_program(&program, &text);
        warm(&program);
        self.kept_in(Git::with_program(program, limit))
    }

    /// Flux's git with a fake in place of `git` that writes down each
    /// call it is handed, for [`Repo::recorded`] to read.
    pub(super) fn recording_git(&self) -> Git {
        let calls = self.dir.join("calls");
        let script = format!(
            "for a in \"$@\"; do printf '%s\\n' \"$a\"; done >> '{0}'; echo --env-- >> '{0}'; env >> '{0}'; echo --end-- >> '{0}'",
            calls.display()
        );
        self.fake_git(&script, ROOM)
    }

    /// What the recording git was handed, call by call: its arguments,
    /// and its environment as `KEY=value` lines.
    pub(super) fn recorded(&self) -> Vec<(Vec<String>, Vec<String>)> {
        let text = std::fs::read_to_string(self.dir.join("calls")).unwrap();
        text.split("--end--\n")
            .filter(|call| !call.is_empty())
            .map(|call| {
                let (args, env) = call.split_once("--env--\n").unwrap();
                (
                    args.lines().map(str::to_owned).collect(),
                    env.lines().map(str::to_owned).collect(),
                )
            })
            .collect()
    }

    fn kept_in(&self, git: Git) -> Git {
        self.isolation()
            .into_iter()
            .fold(git, |git, (key, value)| git.env(key, value))
    }

    /// git as a person would run it, with no setting of Flux's: in
    /// `folder`, given `args`. Its output, whether or not it worked.
    pub(super) fn plain_git_in(&self, folder: &Path, args: &[&str]) -> std::process::Output {
        let inherited = std::env::vars_os().map(|(name, _)| name);
        self.plain_git_command(folder, args, inherited)
            .output()
            .unwrap()
    }

    /// That git, built and not run. Each `GIT_*` name in `inherited`
    /// (the test's own environment) is taken off first. A git hook
    /// sets `GIT_DIR` and `GIT_INDEX_FILE` to the repository that ran
    /// it, and the hooks run these tests: left on, they would turn
    /// this git's `init`, `add` and `commit` on that repository.
    fn plain_git_command(
        &self,
        folder: &Path,
        args: &[&str],
        inherited: impl IntoIterator<Item = OsString>,
    ) -> Command {
        let mut command = Command::new("git");
        for name in inherited {
            if name.as_bytes().starts_with(b"GIT_") {
                command.env_remove(name);
            }
        }
        command
            .args([
                "-c",
                "user.name=Flux Test",
                "-c",
                "user.email=test@flux.invalid",
            ])
            .args(["-c", "protocol.file.allow=always"])
            .args(args)
            .current_dir(folder)
            .envs(self.isolation());
        command
    }

    /// git, as a person would run it, in the repository; it must work.
    pub(super) fn git(&self, args: &[&str]) -> Vec<u8> {
        let output = self.plain_git_in(&self.root, args);
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }

    /// Write `bytes` to the file at `path`, under the root, with any
    /// folders it needs.
    pub(super) fn write(&self, path: impl AsRef<[u8]>, bytes: impl AsRef<[u8]>) {
        let file = self.root.join(OsStr::from_bytes(path.as_ref()));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, bytes).unwrap();
    }

    /// Another repository, `name` in the scratch folder, holding
    /// `files` (each a path and its text) in one commit. Where it is.
    pub(super) fn other_repository(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let other = self.dir.join(name);
        std::fs::create_dir_all(&other).unwrap();
        for (path, text) in files {
            std::fs::write(other.join(path), text).unwrap();
        }
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["add", "-A"],
            &["commit", "-q", "--allow-empty", "-m", "one"],
        ] {
            let output = self.plain_git_in(&other, args);
            assert!(output.status.success(), "git {args:?}: {output:?}");
        }
        other
    }

    /// Stage everything and commit it.
    pub(super) fn commit_all(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.dir));
    }
}

/// Write `text` to `path` as a program (mode 755), from a child: a
/// `sh` that writes the file, sets its mode and ends.
///
/// Not `std::fs::write` here. The tests run on many threads, and a
/// child another test starts while this process has the file open for
/// writing keeps it open until that child starts its own program; run
/// the file in that moment and Linux refuses it ("Text file busy").
/// Here only the child has the file open for writing, and it has
/// ended when this returns. (`/bin/sh` itself was not just written.)
/// Set for a fake git's first run, which then ends at once.
const WARM: &str = "FLUX_FAKE_GIT_WARM";

/// Run the fake git at `program` once, to an end at its first line.
/// macOS looks a program over at its first run, which with many
/// tests at once takes seconds (the time limit's tests saw seven): a
/// test that times a call must not time that.
fn warm(program: &Path) {
    let status = Command::new(program).env(WARM, "1").status().unwrap();
    assert!(status.success(), "warming {}: {status}", program.display());
}

pub(super) fn write_program(path: &Path, text: &str) {
    let mut writer = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let sent = writer.stdin.take().unwrap().write_all(text.as_bytes());
    let output = writer.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "writing the program {}: {}: {}",
        path.display(),
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    sent.unwrap();
}

/// A git hook's variables never reach the harness's git: each `GIT_*`
/// the test inherits is taken off, and only the five that keep git to
/// the scratch folder are set. What is not git's is left as it was.
#[test]
fn no_inherited_git_variable_reaches_the_harness_git() {
    let repo = Repo::new("harness-env");
    let inherited = [
        "GIT_DIR",
        "GIT_INDEX_FILE",
        "GIT_PREFIX",
        "GIT_WORK_TREE",
        "GIT_COMMON_DIR",
        "GIT_CONFIG_GLOBAL",
        "PATH",
        "HOME",
    ]
    .map(OsString::from);
    let command = repo.plain_git_command(repo.root(), &["status"], inherited);
    let built: BTreeMap<&OsStr, Option<&OsStr>> = command.get_envs().collect();
    let dir = repo.dir().as_os_str();
    let xdg = repo.dir().join("xdg");
    let expected: BTreeMap<&OsStr, Option<&OsStr>> = [
        ("GIT_DIR", None),
        ("GIT_INDEX_FILE", None),
        ("GIT_PREFIX", None),
        ("GIT_WORK_TREE", None),
        ("GIT_COMMON_DIR", None),
        ("GIT_CONFIG_GLOBAL", Some(OsStr::new("/dev/null"))),
        ("GIT_CONFIG_SYSTEM", Some(OsStr::new("/dev/null"))),
        ("GIT_CEILING_DIRECTORIES", Some(dir)),
        ("HOME", Some(dir)),
        ("XDG_CONFIG_HOME", Some(xdg.as_os_str())),
    ]
    .into_iter()
    .map(|(name, value)| (OsStr::new(name), value))
    .collect();
    assert_eq!(built, expected);
}
