//! The one place Flux starts `git`.
//!
//! A call is a list of arguments, never a line for a shell, run in
//! the folder it names, with a time limit, its output read up to a
//! cap. Every call carries the settings and environment in
//! `guards.rs`, which keep what a repository's own config says from
//! making `git status` or `git diff` run a program or write to the
//! repository. (A repository's filter programs cannot be named in
//! advance: `calls.rs` finds them and hands their names in.)
//!
//! A call blocks until git ends or its time runs out: the page calls
//! from a worker thread. No thread is started here. git's output is
//! read through a pair of sockets that do not block, looked at in
//! turn with the child, so a full pipe cannot hold git up while
//! Flux waits for it to end.

mod guards;
mod stop;

use std::ffi::{OsStr, OsString};
use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::Duration;

use flux_changes::records::End;
use flux_work::{Cancel, Stopwatch};

use super::AskError;
use guards::{ENV, SETTINGS, filters_off, git_names, taken_off};
use stop::{AFTER_KILL, Process, cancelled, past_cap, past_limit};

/// How long a call may take. A very big repository can pass it on
/// every call (see "Known, and left" in `lib.rs`): the page then
/// gets [`AskError::TimedOut`], never an empty list, and must show it
/// as the repository being too big or too slow to list, with the
/// numbers the error holds: the call, and this limit.
const LIMIT: Duration = Duration::from_secs(5);
/// How much of git's output is read; the rest is cut.
const MOST_OUTPUT: usize = 8 * 1024 * 1024;
/// How much of git's errors is kept: only the first line is shown.
const MOST_ERRORS: usize = 64 * 1024;
/// How long to sleep when git has written nothing new.
const TICK: Duration = Duration::from_millis(1);

/// Which git to run, and how long and how much to wait for it.
#[derive(Clone, Debug)]
pub struct Git {
    program: PathBuf,
    limit: Duration,
    most_output: usize,
    /// More environment, as if Flux had been started with it: tests
    /// keep the owner's config out with it, and stand in for what a
    /// parent process hands down. [`taken_off`] and [`ENV`] still
    /// win.
    env: Vec<(OsString, OsString)>,
    /// Set when the answer is no longer wanted: git is then not
    /// started, or is stopped. `None`: nothing can stop it early.
    cancel: Option<Cancel>,
}

impl Default for Git {
    /// `git`, found on the `PATH`, with five seconds a call.
    fn default() -> Self {
        Self::with_program(PathBuf::from("git"), LIMIT)
    }
}

impl Git {
    /// `program` in place of `git`, with `limit` a call.
    #[must_use]
    pub const fn with_program(program: PathBuf, limit: Duration) -> Self {
        Self {
            program,
            limit,
            most_output: MOST_OUTPUT,
            env: Vec::new(),
            cancel: None,
        }
    }

    /// The same, stopped when `cancel` is set: a call not yet started
    /// starts no git, and a git that runs is killed within a tick.
    #[must_use]
    pub(crate) fn cancelled_by(self, cancel: Cancel) -> Self {
        Self {
            cancel: Some(cancel),
            ..self
        }
    }

    /// Whether the answer is no longer wanted.
    fn is_cancelled(&self) -> bool {
        self.cancel.as_ref().is_some_and(Cancel::is_cancelled)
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
    /// inherits, before [`taken_off`] and [`ENV`] are applied.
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
        if self.is_cancelled() {
            return Err(AskError::Cancelled);
        }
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
        let ended =
            running
                .wait(self.limit, self.cancel.as_ref())
                .map_err(|waited| match waited {
                    Waited::TimedOut => AskError::TimedOut {
                        what: call.what,
                        limit: self.limit,
                    },
                    Waited::Cancelled => AskError::Cancelled,
                    Waited::Broken(error) => broken(error),
                })?;
        ended.reply(call)
    }

    /// `call` as a command for git. Of the environment Flux was
    /// started with (and `env`), each name [`taken_off`] takes off is
    /// not handed to git.
    fn command(&self, call: &Call<'_>) -> Command {
        let mut command = Command::new(&self.program);
        command.arg("-C").arg(call.dir).arg("--no-pager");
        for setting in SETTINGS {
            command.arg("-c").arg(setting);
        }
        command.args(filters_off(call.filters_off));
        command.args(&call.args);
        command.envs(self.env.iter().map(|(key, value)| (key, value)));
        let added = self.env.iter().map(|(name, _)| name.clone());
        let names = inherited_git_names().into_iter().chain(added);
        for name in names.filter(|name| taken_off(name)) {
            command.env_remove(name);
        }
        command.envs(ENV.iter().copied());
        command
    }
}

/// The names that start with `GIT_` in the environment Flux was
/// started with, and no value: the one place the changes read it.
fn inherited_git_names() -> Vec<OsString> {
    git_names(std::env::vars_os())
}

/// One of git's two outputs, read as it comes: a socket, or a
/// stand-in in the tests.
struct Stream<R = UnixStream> {
    socket: R,
    bytes: Vec<u8>,
    most: usize,
    /// More came than `most`.
    over: bool,
    /// git closed it.
    ended: bool,
}

impl<R: Read> Stream<R> {
    const fn new(socket: R, most: usize) -> Self {
        Self {
            socket,
            bytes: Vec::new(),
            most,
            over: false,
            ended: false,
        }
    }

    /// Read what is there now, keeping up to `most`. True when
    /// anything came. It returns once past `most`, and after one read
    /// in each call from then on: what it reads in a call is bounded
    /// by `most` and one buffer, not by git ever pausing, so the
    /// caller gets back to its clock (and stops git, for its output).
    /// Past `most`, what comes is read and dropped, so git is not held
    /// up writing it.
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
                    if self.over {
                        return Ok(came);
                    }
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
    /// It printed more than is read.
    Over,
}

/// Why a wait ended without git ending.
#[derive(Debug)]
enum Waited {
    TimedOut,
    /// Its `Cancel` was set.
    Cancelled,
    Broken(io::Error),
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
    /// Read both outputs until git ends, prints more than is read,
    /// runs past `limit` or `cancel` is set. git is stopped in the last
    /// three cases, and when its output cannot be read. A git that has
    /// ended by the time the cancel is seen keeps its answer.
    fn wait(mut self, limit: Duration, cancel: Option<&Cancel>) -> Result<Ended, Waited> {
        let watch = Stopwatch::start();
        loop {
            match self.look() {
                Ok(Look::Ended(status)) => return Ok(self.ended(Some(status))),
                Ok(Look::Over) => {
                    // The cap ended the call: what was read stands,
                    // cut, however the stop went.
                    past_cap(self.stop());
                    return Ok(self.ended(None));
                }
                Ok(Look::Running) => {}
                Err(error) => {
                    if let Err(stopping) = self.stop() {
                        log::warn!(
                            "git: its output could not be read ({error}), and it could not be stopped: {stopping:?}"
                        );
                    }
                    return Err(Waited::Broken(error));
                }
            }
            if watch.past(limit) {
                return Err(past_limit(self.stop()));
            }
            if cancel.is_some_and(Cancel::is_cancelled) {
                return Err(cancelled(self.stop()));
            }
        }
    }

    /// Read what both outputs hold, and see whether git has ended.
    fn look(&mut self) -> io::Result<Look> {
        let came = self.out.drain()? | self.err.drain()?;
        if self.out.over {
            return Ok(Look::Over);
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

    /// Kill git, and reap it so no zombie is left, waiting
    /// [`AFTER_KILL`] at most.
    fn stop(&mut self) -> Result<(), Waited> {
        stop::stop(&mut self.child, AFTER_KILL)
    }

    fn ended(self, status: Option<ExitStatus>) -> Ended {
        Ended {
            status,
            out: self.out,
            err: self.err,
        }
    }
}

impl Process for Child {
    fn kill(&mut self) -> io::Result<()> {
        Self::kill(self)
    }

    fn ended(&mut self) -> io::Result<bool> {
        Ok(self.try_wait()?.is_some())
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
    use std::io::{self, Read};

    use super::Stream;

    /// A writer that never pauses: each read fills the buffer, for
    /// `left` reads, then would block. It counts the reads.
    struct Flood {
        left: usize,
        reads: usize,
    }

    impl Read for Flood {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.left == 0 {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            self.left -= 1;
            self.reads += 1;
            buffer.fill(b'x');
            Ok(buffer.len())
        }
    }

    /// Past its cap, a stream returns at once, and from then on reads
    /// once a call: not until the writer pauses.
    #[test]
    fn a_stream_past_its_cap_returns_whatever_the_writer_does() {
        let flood = Flood {
            left: 10_000,
            reads: 0,
        };
        let mut stream = Stream::new(flood, 40_000);
        assert!(stream.drain().unwrap());
        assert_eq!(
            (stream.socket.reads, stream.bytes.len(), stream.over),
            (3, 40_000, true)
        );
        assert!(stream.drain().unwrap());
        assert_eq!((stream.socket.reads, stream.bytes.len()), (4, 40_000));
    }

    /// A reader that gives each of its turns in order, so many bytes
    /// or an error of that kind, then would block.
    struct Turns(Vec<Result<usize, io::ErrorKind>>);

    impl Read for Turns {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            let count = self.0.remove(0)?;
            buffer.iter_mut().take(count).for_each(|byte| *byte = b'x');
            Ok(count)
        }
    }

    #[test]
    fn a_read_a_signal_cut_short_is_tried_again() {
        let turns = Turns(vec![Err(io::ErrorKind::Interrupted), Ok(3)]);
        let mut stream = Stream::new(turns, 100);
        assert!(stream.drain().unwrap());
        assert_eq!(stream.bytes, b"xxx");
    }

    #[test]
    fn a_read_that_fails_is_the_stream_s_error() {
        let turns = Turns(vec![Err(io::ErrorKind::BrokenPipe), Ok(3)]);
        let error = Stream::new(turns, 100).drain().unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    }
}
