use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Write as _;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use flux_git::{Git, Patience};
use flux_testdir::Scratch;

// Room for a machine busy with other builds, where a test's limit is not
// what it tests: Flux's five seconds can run out before git has started.
pub(crate) const ROOM: Patience = Patience {
    time: Duration::from_secs(30),
    output: 8 * 1024 * 1024,
};

// Set for a fake git's first run, which then ends at once.
const WARM: &str = "FLUX_FAKE_GIT_WARM";

// A git repository made for one test in a folder of its own, and git run
// there as the test's hands. Neither the owner's config nor any folder
// above the test's own is read: the environment points git's config at
// nothing, its home at the folder, and stops its search for a repository
// at the folder. Nothing the test was started with reaches that git but
// where programs are found, so a hook's `GIT_DIR` cannot point it at a
// real repository.
pub(crate) struct Repo {
    _scratch: Scratch,
    dir: PathBuf,
    root: PathBuf,
}

impl Repo {
    // An empty repository on `main`.
    pub(crate) fn new() -> Self {
        let scratch = Scratch::for_this_test(&[]);
        // git prints a root with links resolved (`/private/var` on a
        // Mac): so is it here, to compare.
        let dir = scratch.path().canonicalize().expect("the folder is there");
        let root = dir.join("repo");
        fs::create_dir_all(&root).expect("a folder");
        let repo = Self {
            _scratch: scratch,
            dir,
            root,
        };
        repo.git(&["init", "-q", "-b", "main"]);
        repo
    }

    // The scratch folder, which holds the repository.
    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    fn environment(&self) -> Vec<(OsString, OsString)> {
        let search = std::env::var_os("PATH").unwrap_or_default();
        let xdg = self.dir.join("xdg");
        let kept: [(&str, &OsStr); 6] = [
            ("PATH", &search),
            ("HOME", self.dir.as_os_str()),
            ("XDG_CONFIG_HOME", xdg.as_os_str()),
            ("GIT_CONFIG_GLOBAL", OsStr::new("/dev/null")),
            ("GIT_CONFIG_SYSTEM", OsStr::new("/dev/null")),
            ("GIT_CEILING_DIRECTORIES", self.dir.as_os_str()),
        ];
        kept.map(|(name, value)| (name.into(), value.to_owned()))
            .into()
    }

    // Flux's git, kept to the scratch folder.
    pub(crate) fn flux_git(&self) -> Git {
        self.flux_git_started_with(&[])
    }

    // The same, as if Flux had been started with these besides.
    pub(crate) fn flux_git_started_with(&self, more: &[(&str, &OsStr)]) -> Git {
        let more = more
            .iter()
            .map(|(name, value)| (name.into(), (*value).to_owned()));
        Git::new(self.environment().into_iter().chain(more)).with_patience(ROOM)
    }

    // Flux's git with a script in place of `git`.
    pub(crate) fn fake_git(&self, script: &str) -> Git {
        let program = self.dir.join("fake-git");
        let text = format!("#!/bin/sh\n[ -n \"${WARM}\" ] && exit 0\n{script}\n");
        write_program(&program, &text);
        warm(&program);
        self.flux_git().run_as(program)
    }

    // With one that writes down each call it is handed, and then makes
    // it of the real git.
    pub(crate) fn recording_git(&self, more: &[(&str, &OsStr)]) -> Git {
        let calls = self.dir.join("calls");
        let script = format!(
            "for a in \"$@\"; do printf '%s\\n' \"$a\"; done >> '{0}'; echo --env-- >> '{0}'; env >> '{0}'; echo --end-- >> '{0}'\nexec git \"$@\"",
            calls.display()
        );
        let program = self.dir.join("recording-git");
        write_program(&program, &format!("#!/bin/sh\n{script}\n"));
        self.flux_git_started_with(more).run_as(program)
    }

    // What the recording git was handed, call by call: its arguments, and
    // its environment as `NAME=value` lines.
    pub(crate) fn recorded(&self) -> Vec<(Vec<String>, Vec<String>)> {
        let text = fs::read_to_string(self.dir.join("calls")).expect("the calls");
        let calls = text.split("--end--\n").filter(|call| !call.is_empty());
        let lines = |part: &str| part.lines().map(str::to_owned).collect();
        calls
            .map(|call| {
                let (arguments, environment) = call.split_once("--env--\n").expect("both parts");
                (lines(arguments), lines(environment))
            })
            .collect()
    }

    // git as a person would run it, with no setting of Flux's, whether or
    // not it works.
    pub(crate) fn try_git_in(&self, folder: &Path, arguments: &[&str]) -> Output {
        let mut command = Command::new("git");
        command
            .args(["-c", "user.name=Flux Test"])
            .args(["-c", "user.email=test@flux.invalid"])
            .args(["-c", "protocol.file.allow=always"])
            .args(arguments)
            .current_dir(folder)
            .env_clear()
            .envs(self.environment());
        command.output().expect("git is installed")
    }

    // In the repository, where it must work.
    pub(crate) fn git(&self, arguments: &[&str]) -> Vec<u8> {
        self.git_in(&self.root, arguments)
    }

    pub(crate) fn git_in(&self, folder: &Path, arguments: &[&str]) -> Vec<u8> {
        let output = self.try_git_in(folder, arguments);
        assert!(
            output.status.success(),
            "git {arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        output.stdout
    }

    // Under the root, with any folders it needs.
    pub(crate) fn write<P: AsRef<[u8]>, B: AsRef<[u8]>>(&self, path: P, bytes: B) {
        let file = self.root.join(OsStr::from_bytes(path.as_ref()));
        fs::create_dir_all(file.parent().expect("a file is in a folder")).expect("a folder");
        fs::write(file, bytes).expect("a file");
    }

    pub(crate) fn commit_all(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    // Another repository in the scratch folder, of these files in one
    // commit.
    pub(crate) fn other_repository(&self, name: &str, files: &[(&str, &str)]) -> PathBuf {
        let other = self.dir.join(name);
        fs::create_dir_all(&other).expect("a folder");
        for (path, text) in files {
            fs::write(other.join(path), text).expect("a file");
        }
        self.git_in(&other, &["init", "-q", "-b", "main"]);
        self.git_in(&other, &["add", "-A"]);
        self.git_in(&other, &["commit", "-q", "--allow-empty", "-m", "one"]);
        other
    }
}

// A Mac looks a program over at its first run, which with many tests at
// once takes seconds: a test that times a call must not time that.
fn warm(program: &Path) {
    let status = Command::new(program).env(WARM, "1").status();
    let status = status.expect("the fake git runs");
    assert!(status.success(), "warming {}: {status}", program.display());
}

// Written by a child, a `sh` that writes the file, sets its mode and ends.
// The tests run on many threads, and a child another test starts while
// this process has the file open for writing keeps it open until that
// child starts its own program: run the file in that moment and Linux
// refuses it ("Text file busy"). Here only the child has it open for
// writing, and has ended when this returns.
pub(crate) fn write_program(path: &Path, text: &str) {
    let mut writer = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("a shell");
    let mut to_it = writer.stdin.take().expect("its input");
    let sent = to_it.write_all(text.as_bytes());
    drop(to_it);
    let output = writer.wait_with_output().expect("the shell ends");
    assert!(
        output.status.success(),
        "writing the program {}: {}: {}",
        path.display(),
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    sent.expect("the program is written");
}
