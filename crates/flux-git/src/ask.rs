mod guards;
mod stop;
mod stream;

use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::io::{self, ErrorKind};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::Duration;

use flux_changes::{End, Totals};

use crate::calls;
use crate::constants::{
    ENVIRONMENT, GIT, IN_FOLDER, LIMIT, MOST_ERRORS, MOST_OUTPUT, NO_PAGER, SET, SETTINGS, TICK,
    TRIES_AFTER_A_KILL,
};
use crate::unasked::{Asked, Unasked};
use guards::{filters_off, taken_off};
use stop::stop;
use stream::Stream;

// How long a call of git's may take, and how much of what it prints is
// read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patience {
    pub time: Duration,
    pub output: usize,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            time: LIMIT,
            output: MOST_OUTPUT,
        }
    }
}

// The one place Flux starts `git`. A call is a list of arguments, never a
// line for a shell, run in the folder it names, with a time limit, its
// output read up to a cap, and the settings and environment that keep what
// a repository's own config says from making it run a program or write to
// the repository.
//
// A call blocks until git ends or its time runs out, so it is made on a
// thread that may wait. No thread is started here. git's output is read
// through a pair of sockets that do not block, looked at in turn with the
// child, so a full pipe cannot hold git up while it is waited for.
#[derive(Clone)]
pub struct Git {
    program: PathBuf,
    // What Flux was started with, of which git is handed all but its own
    // names: where its program is found, and a person's home and config.
    environment: Vec<(OsString, OsString)>,
    patience: Patience,
}

// The environment holds a person's secrets.
impl Debug for Git {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("Git")
            .field("program", &self.program)
            .field("patience", &self.patience)
            .finish_non_exhaustive()
    }
}

pub(crate) struct Call<'a> {
    pub(crate) what: Asked,
    pub(crate) folder: &'a Path,
    pub(crate) arguments: &'static [&'static str],
    // Filter drivers whose programs are set to nothing.
    pub(crate) filters_off: &'a [OsString],
    // An exit code besides 0 that is an answer and no failure.
    pub(crate) also_fine: Option<i32>,
}

pub(crate) struct Reply {
    pub(crate) out: Vec<u8>,
    pub(crate) end: End,
}

// git, ended or stopped, and what it printed.
pub(crate) struct Ended {
    // None where Flux stopped it for printing too much.
    status: Option<ExitStatus>,
    out: Stream<UnixStream>,
    err: Stream<UnixStream>,
}

struct Running {
    child: Child,
    out: Stream<UnixStream>,
    err: Stream<UnixStream>,
}

struct Look {
    came: bool,
    // git printed more than is read.
    is_over: bool,
    ended: Option<ExitStatus>,
}

enum Waited {
    TimedOut,
    Broken(ErrorKind),
}

impl Git {
    #[must_use]
    pub fn new<E>(environment: E) -> Self
    where
        E: IntoIterator<Item = (OsString, OsString)>,
    {
        Self {
            program: PathBuf::from(GIT),
            environment: environment.into_iter().collect(),
            patience: Patience::default(),
        }
    }

    #[must_use]
    pub fn run_as(self, program: PathBuf) -> Self {
        Self { program, ..self }
    }

    #[must_use]
    pub fn with_patience(self, patience: Patience) -> Self {
        Self { patience, ..self }
    }

    // How much is changed in the repository a folder is in. None where it
    // is in none, or in one with no work tree. It waits on git, and so is
    // for a thread that may.
    pub fn changes(&self, folder: &Path) -> Result<Option<Totals>, Unasked> {
        calls::changes(self, folder)
    }

    pub(crate) fn ask(&self, call: &Call<'_>) -> Result<Reply, Unasked> {
        self.run(call)?.reply(call)
    }

    pub(crate) fn run(&self, call: &Call<'_>) -> Result<Ended, Unasked> {
        let what = call.what;
        let broken = |error: io::Error| Unasked::Broken {
            what,
            why: error.kind(),
        };
        let (out, out_of_gits) = UnixStream::pair().map_err(broken)?;
        let (err, err_of_gits) = UnixStream::pair().map_err(broken)?;
        out.set_nonblocking(true).map_err(broken)?;
        err.set_nonblocking(true).map_err(broken)?;
        let mut command = self.command(call);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::from(OwnedFd::from(out_of_gits)))
            .stderr(Stdio::from(OwnedFd::from(err_of_gits)));
        let child = command.spawn().map_err(|error| match error.kind() {
            ErrorKind::NotFound => Unasked::NoGit,
            _ => broken(error),
        })?;
        // The command holds git's ends of the sockets: until they close,
        // no end of output is seen.
        drop(command);
        let running = Running {
            child,
            out: Stream::new(out, self.patience.output),
            err: Stream::new(err, MOST_ERRORS),
        };
        let limit = self.patience.time;
        running
            .wait(tries_in(limit))
            .map_err(|waited| match waited {
                Waited::TimedOut => Unasked::TimedOut { what, limit },
                Waited::Broken(why) => Unasked::Broken { what, why },
            })
    }

    fn command(&self, call: &Call<'_>) -> Command {
        let mut command = Command::new(&self.program);
        command.arg(IN_FOLDER).arg(call.folder).arg(NO_PAGER);
        for setting in SETTINGS {
            command.arg(SET).arg(setting);
        }
        command.args(filters_off(call.filters_off));
        command.args(call.arguments);
        command.env_clear();
        let handed = self.environment.iter();
        let kept = handed.filter(|(name, _)| !taken_off(name));
        command.envs(kept.map(|(name, value)| (name, value)));
        command.envs(ENVIRONMENT);
        command
    }
}

fn tries_in(time: Duration) -> u32 {
    let ticks = time.as_millis().checked_div(TICK.as_millis());
    ticks.map_or(u32::MAX, |ticks| u32::try_from(ticks).unwrap_or(u32::MAX))
}

impl Running {
    // Until git ends, prints more than is read, or has been slept on that
    // many times: it is stopped in the last two cases, and where its output
    // cannot be read.
    fn wait(mut self, tries: u32) -> Result<Ended, Waited> {
        let mut slept = 0_u32;
        loop {
            let look = match self.look() {
                Ok(look) => look,
                Err(error) => {
                    stop(&mut self.child, TRIES_AFTER_A_KILL);
                    return Err(Waited::Broken(error.kind()));
                }
            };
            if look.ended.is_some() {
                return Ok(self.ended(look.ended));
            }
            // What was read stands, cut, however the stop goes.
            if look.is_over {
                stop(&mut self.child, TRIES_AFTER_A_KILL);
                return Ok(self.ended(None));
            }
            if look.came {
                continue;
            }
            if slept >= tries {
                stop(&mut self.child, TRIES_AFTER_A_KILL);
                return Err(Waited::TimedOut);
            }
            thread::sleep(TICK);
            slept = slept.saturating_add(1);
        }
    }

    fn look(&mut self) -> io::Result<Look> {
        let came = self.out.drain()? | self.err.drain()?;
        let ended = if self.out.is_over {
            None
        } else {
            self.child.try_wait()?
        };
        if ended.is_some() {
            // What it wrote before it ended is all there to read.
            self.out.drain()?;
            self.err.drain()?;
        }
        Ok(Look {
            came,
            is_over: self.out.is_over,
            ended,
        })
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
    // Whether it failed and said why in these words. What it said is
    // looked at and never kept: it may name a person's files.
    pub(crate) fn failed_saying(&self, words: &[u8]) -> bool {
        let failed = self.status.is_some_and(|status| !status.success());
        let said = self.err.bytes.windows(words.len());
        failed && said.into_iter().any(|window| window == words)
    }

    pub(crate) fn reply(self, call: &Call<'_>) -> Result<Reply, Unasked> {
        let what = call.what;
        let Some(status) = self.status else {
            return Ok(Reply {
                out: self.out.bytes,
                end: End::Cut,
            });
        };
        match status.code() {
            None => return Err(Unasked::Killed { what }),
            Some(0_i32) => {}
            Some(code) if Some(code) == call.also_fine => {}
            Some(code) => return Err(Unasked::Failed { what, code }),
        }
        let end = if self.out.is_over {
            End::Cut
        } else {
            End::Whole
        };
        Ok(Reply {
            out: self.out.bytes,
            end,
        })
    }
}
