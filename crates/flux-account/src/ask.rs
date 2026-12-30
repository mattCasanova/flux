mod stream;

use std::ffi::OsStr;
use std::io::{self, ErrorKind};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::Duration;

use crate::constants::{MOST_OUTPUT, TICK, TRIES_AFTER_A_KILL};
use crate::error::{Asked, Unasked};
use stream::Stream;

pub(crate) struct Call<'a> {
    pub(crate) what: Asked,
    pub(crate) program: &'a Path,
    pub(crate) arguments: &'a [&'a OsStr],
    pub(crate) limit: Duration,
}

enum Ended {
    Whole(ExitStatus),
    TooMuch,
    TimedOut,
}

struct Running {
    child: Child,
    out: Stream<UnixStream>,
}

// The one place Flux starts a program to ask of the account: a list of
// arguments, never a line for a shell, with no environment and a time
// limit, and what it prints read up to a cap.
//
// It blocks until the program ends or its time runs out. What is printed
// is read through a socket that does not block, looked at in turn with
// the child, so that nothing but the time limit is waited on.
pub(crate) fn ask(call: &Call<'_>) -> Result<Vec<u8>, Unasked> {
    let what = call.what;
    let broken = |error: io::Error| Unasked::Broken {
        what,
        why: error.kind(),
    };
    let (out, the_programs) = UnixStream::pair().map_err(broken)?;
    out.set_nonblocking(true).map_err(broken)?;
    let mut command = Command::new(call.program);
    command
        .args(call.arguments)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::from(OwnedFd::from(the_programs)))
        .stderr(Stdio::null());
    let child = command.spawn().map_err(|error| match error.kind() {
        ErrorKind::NotFound => Unasked::NotThere { what },
        _ => broken(error),
    })?;
    // The command holds the program's end of the socket: until it
    // closes, no end of output is seen.
    drop(command);
    let mut running = Running {
        child,
        out: Stream::new(out, MOST_OUTPUT),
    };
    let ended = running.wait(tries_in(call.limit)).map_err(broken);
    if !matches!(ended, Ok(Ended::Whole(_))) {
        stop(&mut running.child, what);
    }
    match ended? {
        Ended::TooMuch => Err(Unasked::TooMuch { what }),
        Ended::TimedOut => Err(Unasked::TimedOut {
            what,
            limit: call.limit,
        }),
        Ended::Whole(status) => match status.code() {
            None => Err(Unasked::Killed { what }),
            Some(0_i32) => Ok(running.out.bytes),
            Some(code) => Err(Unasked::Failed { what, code }),
        },
    }
}

fn tries_in(time: Duration) -> u32 {
    let ticks = time.as_millis().checked_div(TICK.as_millis());
    ticks.map_or(u32::MAX, |ticks| u32::try_from(ticks).unwrap_or(u32::MAX))
}

impl Running {
    fn wait(&mut self, tries: u32) -> io::Result<Ended> {
        let mut slept = 0_u32;
        loop {
            let came = self.out.drain()?;
            if self.out.is_over {
                return Ok(Ended::TooMuch);
            }
            if let Some(status) = self.child.try_wait()? {
                // What it wrote before it ended is all there to read.
                self.out.drain()?;
                return Ok(if self.out.is_over {
                    Ended::TooMuch
                } else {
                    Ended::Whole(status)
                });
            }
            if came {
                continue;
            }
            if slept >= tries {
                return Ok(Ended::TimedOut);
            }
            thread::sleep(TICK);
            slept = slept.saturating_add(1);
        }
    }
}

// A kill, then a wait with a limit of its own, so a program the kill
// cannot end does not hold Flux's start. A kill that fails is said and
// the program waited for all the same: one that had ended fails it.
fn stop(child: &mut Child, what: Asked) {
    if let Err(error) = child.kill() {
        log::warn!("{what} could not be killed: {error}");
    }
    for _ in 0..TRIES_AFTER_A_KILL {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) => thread::sleep(TICK),
            Err(error) => {
                log::warn!("{what} was killed, and could not be waited for: {error}");
                return;
            }
        }
    }
    log::warn!("{what} had not ended {TRIES_AFTER_A_KILL} ticks after it was killed, and is left");
}
