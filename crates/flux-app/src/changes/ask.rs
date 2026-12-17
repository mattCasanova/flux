//! The one place Flux starts `git`.
//!
//! A call is a list of arguments, never a line for a shell, run in
//! the folder it names, with a time limit, its output read up to a
//! cap. Every call carries the settings in [`SETTINGS`], [`ENV`] and
//! [`UNSET`], which keep what a repository's own config says from
//! making `git status` or `git diff` run a program or write to the
//! repository. (A repository's filter programs cannot be named in
//! advance: `calls.rs` finds them and hands their names in.)
//!
//! A call blocks until git ends or its time runs out: the page calls
//! from a worker thread. No thread is started here. git's output is
//! read through a pair of sockets that do not block, looked at in
//! turn with the child, so a full pipe cannot hold git up while
//! Flux waits for it to end.

use std::ffi::{OsStr, OsString};
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::Duration;

use flux_changes::records::End;

use super::AskError;
use crate::stopwatch::Stopwatch;

/// How long a call may take.
const LIMIT: Duration = Duration::from_secs(5);
/// How much of git's output is read; the rest is cut.
const MOST_OUTPUT: usize = 8 * 1024 * 1024;
/// How much of git's errors is kept: only the first line is shown.
const MOST_ERRORS: usize = 64 * 1024;
/// How long to sleep when git has written nothing new.
const TICK: Duration = Duration::from_millis(1);

/// `-c` settings for every call. A setting given this way outranks
/// the repository's config.
const SETTINGS: &[&str] = &[
    // The file-system monitor is a program the config names, and
    // status and diff start it.
    "core.fsmonitor=false",
    // Hooks are where the config says. `git diff` refreshes the
    // index, and writing it runs `post-index-change`.
    "core.hooksPath=/dev/null",
    // A program to show diffs with (`--no-ext-diff` as well).
    "diff.external=",
    // Writing the untracked cache would write the index.
    "core.untrackedCache=false",
    // An object a partial clone lacks is not fetched: a fetch runs
    // `remote.<name>.uploadpack` or `core.sshCommand`.
    "protocol.allow=never",
    // A bare repository is not found by walking up from a folder: one
    // among a project's files may carry any config.
    "safe.bareRepository=explicit",
    // Paths with any bytes are printed as they are (`-z` does too).
    "core.quotepath=false",
    // Nothing is shown through a pager (`--no-pager` as well).
    "core.pager=cat",
    // An empty line around a change keeps its leading space.
    "diff.suppressBlankEmpty=false",
];

/// Environment set for every call.
const ENV: &[(&str, &str)] = &[
    // No lock is taken for a refresh of the index that is only a
    // help: the user's own git in a pane is not refused for it.
    ("GIT_OPTIONAL_LOCKS", "0"),
    // Nothing waits for a password.
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_PAGER", "cat"),
    // A partial clone's missing objects are not fetched (git 2.44
    // and later; `protocol.allow=never` stops older ones).
    ("GIT_NO_LAZY_FETCH", "1"),
    // A path is a path: `*` or `:(exclude)` in a file's name is not
    // read as a pattern.
    ("GIT_LITERAL_PATHSPECS", "1"),
    // git's messages in English, so "not a git repository" is known.
    ("LC_ALL", "C"),
    // No trace2 file is written. The system's or the user's config
    // may name one (`trace2.eventTarget` and the like), `-c` cannot
    // turn it off, and taking these away leaves the config's in force:
    // `0` turns it off.
    ("GIT_TRACE2", "0"),
    ("GIT_TRACE2_EVENT", "0"),
    ("GIT_TRACE2_PERF", "0"),
];

/// Environment taken away: each would point git at another
/// repository or index, add settings, name a diff program, or have
/// git write a trace of the call to a file.
const UNSET: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_NAMESPACE",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_COUNT",
    "GIT_EXTERNAL_DIFF",
    "GIT_DIFF_OPTS",
    "GIT_ATTR_SOURCE",
    "GIT_TRACE",
];

/// Which git to run, and how long and how much to wait for it.
#[derive(Clone, Debug)]
pub(crate) struct Git {
    program: PathBuf,
    limit: Duration,
    most_output: usize,
    /// More environment, as if Flux had been started with it: tests
    /// keep the owner's config out with it, and stand in for what a
    /// parent process hands down. [`UNSET`] and [`ENV`] still win.
    env: Vec<(OsString, OsString)>,
}

impl Default for Git {
    /// `git`, found on the `PATH`, with five seconds a call.
    fn default() -> Self {
        Self::with_program(PathBuf::from("git"), LIMIT)
    }
}

impl Git {
    /// `program` in place of `git`, with `limit` a call.
    pub(crate) const fn with_program(program: PathBuf, limit: Duration) -> Self {
        Self {
            program,
            limit,
            most_output: MOST_OUTPUT,
            env: Vec::new(),
        }
    }

    /// The same, reading at most `most` bytes of what git prints.
    #[cfg(test)]
    pub(crate) fn most_output(self, most: usize) -> Self {
        Self {
            most_output: most,
            ..self
        }
    }

    /// The same, with `key` set to `value` in the environment git
    /// inherits, before [`UNSET`] and [`ENV`] are applied.
    #[cfg(test)]
    pub(crate) fn env(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }
}

/// One call: where, what, and what counts as an answer.
pub(super) struct Call<'a> {
    /// What to call it in an error: `git status`.
    pub(super) what: &'static str,
    /// The folder git is run in (`-C`).
    pub(super) dir: &'a Path,
    /// The command and its arguments, after the settings.
    pub(super) args: Vec<OsString>,
    /// Filter drivers whose programs are set to nothing.
    pub(super) filters_off: &'a [OsString],
    /// Exit codes besides 0 that are answers, not failures.
    pub(super) also_fine: &'static [i32],
}

/// What git printed, and whether all of it was read.
#[derive(Debug)]
pub(super) struct Reply {
    pub(super) out: Vec<u8>,
    pub(super) end: End,
}

impl Git {
    /// Run `call`, wait for it, and read what it printed.
    pub(super) fn ask(&self, call: &Call<'_>) -> Result<Reply, AskError> {
        let broken = |error: io::Error| AskError::Broken {
            what: call.what,
            error: error.to_string(),
        };
        let (out, out_theirs) = UnixStream::pair().map_err(broken)?;
        let (err, err_theirs) = UnixStream::pair().map_err(broken)?;
        out.set_nonblocking(true).map_err(broken)?;
        err.set_nonblocking(true).map_err(broken)?;
        let mut command = self.command(call);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::from(OwnedFd::from(out_theirs)))
            .stderr(Stdio::from(OwnedFd::from(err_theirs)));
        let child = command.spawn().map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => AskError::NoGit(self.program.clone()),
            _ => broken(error),
        })?;
        // The command holds git's ends of the sockets: until they
        // close, no end of output is seen.
        drop(command);
        let running = Running {
            child,
            out: Stream::new(out, self.most_output),
            err: Stream::new(err, MOST_ERRORS),
        };
        let ended = running.wait(self.limit).map_err(|waited| match waited {
            Waited::TimedOut => AskError::TimedOut {
                what: call.what,
                limit: self.limit,
            },
            Waited::Broken(error) => broken(error),
        })?;
        ended.reply(call)
    }

    fn command(&self, call: &Call<'_>) -> Command {
        let mut command = Command::new(&self.program);
        command.arg("-C").arg(call.dir).arg("--no-pager");
        for setting in SETTINGS {
            command.arg("-c").arg(setting);
        }
        command.args(filters_off(call.filters_off));
        command.args(&call.args);
        command.envs(self.env.iter().map(|(key, value)| (key, value)));
        for name in UNSET {
            command.env_remove(name);
        }
        command.envs(ENV.iter().copied());
        command
    }
}

/// `-c` settings that give each filter driver named no programs:
/// `filter.<name>.clean`, `.smudge` and `.process` empty, and
/// `.required` false. (`calls.rs` refuses a name with `=` in it,
/// which `-c` would cut short.)
fn filters_off(names: &[OsString]) -> Vec<OsString> {
    let mut args = Vec::new();
    for name in names {
        for setting in ["clean=", "smudge=", "process=", "required=false"] {
            let mut arg = OsString::from("filter.");
            arg.push(name);
            arg.push(".");
            arg.push(setting);
            args.extend([OsString::from("-c"), arg]);
        }
    }
    args
}

/// One of git's two outputs, read as it comes.
struct Stream {
    socket: UnixStream,
    bytes: Vec<u8>,
    most: usize,
    /// More came than `most`.
    over: bool,
    /// git closed it.
    ended: bool,
}

impl Stream {
    const fn new(socket: UnixStream, most: usize) -> Self {
        Self {
            socket,
            bytes: Vec::new(),
            most,
            over: false,
            ended: false,
        }
    }

    /// Read what is there now, keeping up to `most`. True when
    /// anything came.
    fn drain(&mut self) -> io::Result<bool> {
        let mut buffer = [0_u8; 16 * 1024];
        let mut came = false;
        while !self.ended {
            match self.socket.read(&mut buffer) {
                Ok(0) => self.ended = true,
                Ok(count) => {
                    came = true;
                    let (read, _) = buffer.split_at(count);
                    let room = self.most.saturating_sub(self.bytes.len());
                    let (kept, over) = read.split_at(read.len().min(room));
                    self.bytes.extend_from_slice(kept);
                    self.over |= !over.is_empty();
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(came),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        Ok(came)
    }
}

/// What a look at git found.
enum Look {
    Running,
    Ended(ExitStatus),
    /// Flux stopped it for printing more than is read.
    Stopped,
}

/// Why a wait ended without git ending.
#[derive(Debug)]
enum Waited {
    TimedOut,
    Broken(io::Error),
}

/// git ran past its time limit, and Flux tried to stop it: `stopped`
/// is how that went. It is a timeout either way; a kill that failed
/// is logged, as git may still be running.
fn past_limit(stopped: io::Result<()>) -> Waited {
    if let Err(error) = stopped {
        log::warn!("git ran past its time limit and could not be stopped: {error}");
    }
    Waited::TimedOut
}

struct Running {
    child: Child,
    out: Stream,
    err: Stream,
}

/// git, ended or stopped, and what it printed.
struct Ended {
    /// `None` when Flux stopped it for printing too much.
    status: Option<ExitStatus>,
    out: Stream,
    err: Stream,
}

impl Running {
    /// Read both outputs until git ends, prints more than is read, or
    /// runs past `limit`. git is stopped in the last two cases, and
    /// when its output cannot be read.
    fn wait(mut self, limit: Duration) -> Result<Ended, Waited> {
        let watch = Stopwatch::start();
        loop {
            match self.look() {
                Ok(Look::Ended(status)) => return Ok(self.ended(Some(status))),
                Ok(Look::Stopped) => return Ok(self.ended(None)),
                Ok(Look::Running) => {}
                Err(error) => {
                    if let Err(stopping) = self.stop() {
                        log::warn!(
                            "git: its output could not be read ({error}), and it could not be stopped: {stopping}"
                        );
                    }
                    return Err(Waited::Broken(error));
                }
            }
            if watch.past(limit) {
                return Err(past_limit(self.stop()));
            }
        }
    }

    /// Read what both outputs hold, and see whether git has ended.
    fn look(&mut self) -> io::Result<Look> {
        let came = self.out.drain()? | self.err.drain()?;
        if self.out.over {
            self.stop()?;
            return Ok(Look::Stopped);
        }
        if let Some(status) = self.child.try_wait()? {
            // What it wrote before it ended is all there to read.
            self.out.drain()?;
            self.err.drain()?;
            return Ok(Look::Ended(status));
        }
        if !came {
            std::thread::sleep(TICK);
        }
        Ok(Look::Running)
    }

    /// Kill git, and wait for it so no zombie is left.
    fn stop(&mut self) -> io::Result<()> {
        self.child.kill()?;
        self.child.wait()?;
        Ok(())
    }

    fn ended(self, status: Option<ExitStatus>) -> Ended {
        Ended {
            status,
            out: self.out,
            err: self.err,
        }
    }
}

impl Ended {
    fn reply(self, call: &Call<'_>) -> Result<Reply, AskError> {
        let Some(status) = self.status else {
            return Ok(Reply {
                out: self.out.bytes,
                end: End::Cut,
            });
        };
        let fine = match status.code() {
            Some(code) => code == 0 || call.also_fine.contains(&code),
            None => false,
        };
        if !fine {
            return Err(AskError::Failed {
                what: call.what,
                code: status.code(),
                stderr: first_line(&self.err.bytes),
            });
        }
        let end = if self.out.over { End::Cut } else { End::Whole };
        Ok(Reply {
            out: self.out.bytes,
            end,
        })
    }
}

/// What git said on stderr, in one line: the first that says why it
/// failed (`fatal:` or `error:`), else the first.
fn first_line(bytes: &[u8]) -> String {
    let mut lines = bytes.split(|b| *b == b'\n').filter(|line| !line.is_empty());
    let why = lines
        .clone()
        .find(|line| line.starts_with(b"fatal: ") || line.starts_with(b"error: "));
    match why.or_else(|| lines.next()) {
        Some(line) => String::from_utf8_lossy(line).trim_end().to_owned(),
        None => String::new(),
    }
}

/// A path as an argument.
pub(super) fn arg(path: &[u8]) -> OsString {
    OsStr::from_bytes(path).to_os_string()
}

#[cfg(test)]
mod tests {
    use log::Level;

    use super::{Waited, past_limit};

    #[test]
    fn a_kill_that_fails_past_the_limit_is_still_a_timeout_and_is_logged() {
        let failed = std::io::Error::other("no such process");
        let (waited, log) = flux_testlog::logged(|| past_limit(Err(failed)));
        let Waited::TimedOut = waited else {
            panic!("{waited:?}")
        };
        assert_eq!(
            log,
            [(
                Level::Warn,
                "git ran past its time limit and could not be stopped: no such process".to_owned()
            )]
        );
        let (waited, log) = flux_testlog::logged(|| past_limit(Ok(())));
        let Waited::TimedOut = waited else {
            panic!("{waited:?}")
        };
        assert_eq!(log, []);
    }
}
