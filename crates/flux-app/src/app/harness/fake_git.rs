//! A stand-in for git, for the app's tests: a `sh` script in the
//! test's own scratch folder. It writes down each call, waits while a
//! `hold` file is there (the child waits, not the test), and answers
//! from canned files. No test runs the real git.
//!
//! A folder is in a repository when it, or a folder above it, holds a
//! `.fake-git` folder: that folder is the root, and its `status` file
//! is what `git status` prints. The filter drivers are none, and each
//! side's counts (`git diff --numstat`) are empty unless a canned
//! `numstat-staged` or `numstat-tree` is there. A file's diff is its
//! canned `patch-NAME`, by the file's name, or nothing. The branches
//! (`git for-each-ref`) are a canned `branches`, or none.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use flux_git::Git;
use flux_work::Pool;

use super::scratch::Scratch;
use super::test_app::TestApp;

/// Long enough for any fake git to answer, or a pool to fall idle,
/// on a loaded machine; a test waits this long only when it fails.
pub(super) const ROOM: Duration = Duration::from_secs(30);

/// The script. `@HERE@` is the scratch folder.
const SCRIPT: &str = r#"#!/bin/sh
here='@HERE@'
dir=.
while [ $# -gt 0 ]; do
    case "$1" in
        -C) dir=$2; shift 2 ;;
        -c) shift 2 ;;
        --no-pager) shift ;;
        *) break ;;
    esac
done
printf '%s\t%s\n' "$dir" "$*" >> "$here/calls"
while [ -e "$here/hold" ]; do sleep 0.01; done
cd "$dir" || exit 128
top=$(pwd -P)
until [ -d "$top/.fake-git" ]; do
    if [ "$top" = / ]; then
        echo 'fatal: not a git repository (or any of the parent directories): .git' >&2
        exit 128
    fi
    top=$(dirname "$top")
done
canned="$top/.fake-git"
case "$1" in
    rev-parse) printf '%s\n' "$top" ;;
    config) exit 1 ;;
    for-each-ref) [ -e "$canned/branches" ] && cat "$canned/branches"; exit 0 ;;
    status) cat "$canned/status" ;;
    diff|diff-files|diff-index)
        case " $* " in
            *" --numstat "*)
                if [ "$1" = diff ]; then side=staged; else side=tree; fi
                [ -e "$canned/numstat-$side" ] && cat "$canned/numstat-$side"
                exit 0 ;;
        esac
        for last; do :; done
        patch="$canned/patch-$(basename "$last")"
        [ -e "$patch" ] && cat "$patch"
        # `--no-index` says the files differ by its status.
        case " $* " in *" --no-index "*) exit 1 ;; esac
        exit 0 ;;
    *) echo "fatal: the fake git has no answer for $1" >&2; exit 2 ;;
esac
"#;

/// What `git status` prints of a repository on `main` with one file
/// changed in the tree and one new.
pub(super) const TWO_FILES: &str = "# branch.oid 0123456789abcdef0123456789abcdef01234567\0# branch.head main\0\
1 .M N... 100644 100644 100644 0123456789abcdef0123456789abcdef01234567 0123456789abcdef0123456789abcdef01234567 a.txt\0\
? new.txt\0";

/// A fake git, its scratch folder, and the repositories made there.
pub(super) struct FakeGit {
    scratch: Scratch,
}

impl FakeGit {
    /// A fake git in a scratch folder of its own, named for the test.
    pub(super) fn new(name: &str) -> Self {
        let scratch = Scratch::new(&format!("git-{name}"));
        let text = SCRIPT.replace("@HERE@", &scratch.dir().display().to_string());
        write_program(&scratch.dir().join("git"), &text);
        Self { scratch }
    }

    /// The git a test app is to run.
    pub(super) fn git(&self) -> Git {
        Git::with_program(self.scratch.dir().join("git"), ROOM)
    }

    /// A folder here that is in no repository, made.
    pub(super) fn plain(&self, name: &str) -> PathBuf {
        self.scratch.folder(name)
    }

    /// A folder here that is a repository's root, made, whose `git
    /// status` prints `status`.
    pub(super) fn repository(&self, name: &str, status: &str) -> PathBuf {
        let root = self.scratch.folder(name);
        self.make_repository(&root, status);
        root
    }

    /// Make `folder` a repository's root, as `git init` would.
    pub(super) fn make_repository(&self, folder: &Path, status: &str) {
        let canned = folder.join(".fake-git");
        std::fs::create_dir_all(&canned).unwrap();
        std::fs::write(canned.join("status"), status).unwrap();
        assert!(
            folder.starts_with(self.scratch.dir()),
            "outside the scratch folder"
        );
    }

    /// The branches of the repository at `root`, newest commit first,
    /// as `git for-each-ref` prints them: each a name, whether it is
    /// checked out, its last commit's time in seconds since 1970, and
    /// its subject.
    pub(super) fn branches(&self, root: &Path, branches: &[(&str, bool, u64, &str)]) {
        assert!(
            root.starts_with(self.scratch.dir()),
            "outside the scratch folder"
        );
        let listed: Vec<String> = branches
            .iter()
            .map(|(name, current, time, subject)| {
                let mark = if *current { '*' } else { ' ' };
                format!("refs/heads/{name}\0{mark}\0{time}\0{subject}\0\n")
            })
            .collect();
        std::fs::write(root.join(".fake-git/branches"), listed.concat()).unwrap();
    }

    /// What a diff of the file named `name` in the repository at
    /// `root` prints.
    pub(super) fn patch(&self, root: &Path, name: &str, text: &str) {
        assert!(
            root.starts_with(self.scratch.dir()),
            "outside the scratch folder"
        );
        std::fs::write(root.join(".fake-git").join(format!("patch-{name}")), text).unwrap();
    }

    /// Hold every call from now on until [`Self::let_go`].
    pub(super) fn hold(&self) {
        std::fs::write(self.scratch.dir().join("hold"), "").unwrap();
    }

    pub(super) fn let_go(&self) {
        std::fs::remove_file(self.scratch.dir().join("hold")).unwrap();
    }

    /// How many calls of `command` (`status`, `rev-parse`) were made
    /// in `folder`, a repository's root or any folder here.
    pub(super) fn count(&self, command: &str, folder: &Path) -> usize {
        let folder = folder.canonicalize().unwrap();
        self.calls()
            .iter()
            .filter(|(dir, words)| {
                words.split(' ').next() == Some(command)
                    && Path::new(dir).canonicalize().unwrap() == folder
            })
            .count()
    }

    /// How many calls were made at all.
    pub(super) fn all_calls(&self) -> usize {
        self.calls().len()
    }

    /// Each call: the folder it was made in, and its words after the
    /// settings.
    fn calls(&self) -> Vec<(String, String)> {
        let file = self.scratch.dir().join("calls");
        if !file.exists() {
            return Vec::new();
        }
        std::fs::read_to_string(file)
            .unwrap()
            .lines()
            .map(|line| {
                let (dir, words) = line.split_once('\t').unwrap();
                (dir.to_owned(), words.to_owned())
            })
            .collect()
    }
}

/// Write `text` to `path` as a program, from a child `sh` that writes
/// it, sets its mode and ends: Flux's own process never has a program
/// open for writing, which another test's child could keep open and
/// so make the file busy when it is run.
fn write_program(path: &Path, text: &str) {
    let status = Command::new("/bin/sh")
        .args([
            "-c",
            "printf '%s' \"$2\" > \"$1\" && chmod 755 \"$1\"",
            "sh",
        ])
        .arg(path)
        .arg(text)
        .stdin(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "writing {}: {status}", path.display());
}

/// The app's git work on `git`, with a pool of its own that wakes
/// nothing: a test takes the news itself ([`TestApp::settle_git`]).
pub(super) fn git_work(git: Git) -> crate::app::GitWork {
    let pool = Pool::new(NonZeroUsize::new(2).unwrap(), Arc::new(|| {})).unwrap();
    crate::app::GitWork::new(git, Arc::new(pool))
}

/// The git of a test app no fake stands in for: a path that does not
/// exist, so no process starts, and each folder asked is `NoGit`.
pub(super) fn no_git() -> Git {
    let missing = missing_git();
    assert!(!missing.exists(), "{} is there", missing.display());
    Git::with_program(missing, ROOM)
}

/// The path [`no_git`] runs: never made.
pub(super) fn missing_git() -> PathBuf {
    std::env::temp_dir()
        .join(format!("flux-no-git-{}", std::process::id()))
        .join("git")
}

impl TestApp {
    /// The app asks `fake` from now on, with a hub that knows nothing.
    pub(super) fn stand_in_git(&mut self, fake: &FakeGit) {
        self.app.git = git_work(fake.git());
    }

    /// Wait until git has answered everything asked, the answers to
    /// news included, taking the news as the event loop does. Never
    /// while a fake is held: it would wait out its room and fail.
    pub(super) fn settle_git(&mut self) {
        loop {
            assert!(self.app.git.wait_idle(ROOM), "git did not answer");
            if !self.app.take_git_news() {
                return;
            }
        }
    }
}
