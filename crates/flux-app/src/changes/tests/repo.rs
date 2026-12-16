//! A git repository made for one test in a folder of its own, and
//! git run there as the test's hands. Neither the owner's config nor
//! any folder above the test's own is read: the environment points
//! git's config at nothing, its home at the folder, and stops its
//! search for a repository at the folder.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::changes::ask::Git;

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

    /// Flux's git, kept to the scratch folder.
    pub(super) fn flux_git(&self) -> Git {
        self.isolation()
            .into_iter()
            .fold(Git::default(), |git, (key, value)| git.env(key, value))
    }

    /// Flux's git with another program in place of `git`.
    pub(super) fn fake_git(&self, script: &str, limit: Duration) -> Git {
        let program = self.dir.join("fake-git");
        std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        Git::with_program(program, limit)
    }

    /// git as a person would run it, with no setting of Flux's: in
    /// `folder`, given `args`. Its output, whether or not it worked.
    pub(super) fn plain_git_in(&self, folder: &Path, args: &[&str]) -> std::process::Output {
        Command::new("git")
            .args([
                "-c",
                "user.name=Flux Test",
                "-c",
                "user.email=test@flux.invalid",
            ])
            .args(["-c", "protocol.file.allow=always"])
            .args(args)
            .current_dir(folder)
            .envs(self.isolation())
            .output()
            .unwrap()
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
