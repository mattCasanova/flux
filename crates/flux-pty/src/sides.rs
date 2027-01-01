use std::io::{self, Read, Write};
use std::sync::Arc;
use std::time::Duration;
use std::{fmt, hint};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;

use crate::constants::{LOOKS_AGAIN, PAUSE_BETWEEN_LOOKS};
use crate::pty::Master;

// What reads a PTY: what its program writes. A read waits until
// there is something, and gives 0 once the program's end is closed,
// which is when the program has ended.
pub struct PtyReader {
    master: Arc<Master>,
}

// What writes to a PTY: what its program reads. A write waits while
// the program is not reading and the system's buffer is full, so it
// belongs on no thread that must not wait.
pub struct PtyWriter {
    master: Arc<Master>,
}

impl PtyReader {
    pub(crate) const fn new(master: Arc<Master>) -> Self {
        Self { master }
    }

    // A read that waits no longer than `limit` for something to read,
    // and gives None where nothing came in that time: for whoever
    // must do something by a set time whether or not the program
    // writes.
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "a read takes from the PTY, and is one reader's at a time, as `Read::read` has it"
    )]
    pub fn read_within(&mut self, buf: &mut [u8], limit: Duration) -> io::Result<Option<usize>> {
        self.read_until(buf, Some(limit))
    }

    // None only where there is a limit and it passed.
    fn read_until(&self, buf: &mut [u8], limit: Option<Duration>) -> io::Result<Option<usize>> {
        let mut master: &Master = &self.master;
        let mut looked_again = 0_u32;
        loop {
            match master.read(buf) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                // A Mac hands over a PTY's bytes 1,024 at a read, and a
                // program that writes without a stop has the next
                // ready within microseconds. To sleep for them and be
                // woken costs more than the bytes take to read, so the
                // PTY is looked at a few times more first.
                Err(error)
                    if error.kind() == io::ErrorKind::WouldBlock && looked_again < LOOKS_AGAIN =>
                {
                    looked_again += 1;
                    // Each look takes the PTY's lock, which the
                    // program needs to write. Looks with nothing
                    // between them slowed a program that writes a
                    // line at a time.
                    for _ in 0..PAUSE_BETWEEN_LOOKS {
                        hint::spin_loop();
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    let revents = match limit {
                        None => wait(master, PollFlags::IN)?,
                        Some(limit) => match wait_within(master, PollFlags::IN, limit)? {
                            Some(revents) => revents,
                            None => return Ok(None),
                        },
                    };
                    if hung_up(revents) && !revents.contains(PollFlags::IN) {
                        return Ok(Some(0));
                    }
                }
                Err(error) if is_the_end(&error) => return Ok(Some(0)),
                read => return read.map(Some),
            }
        }
    }
}

impl PtyWriter {
    pub(crate) const fn new(master: Arc<Master>) -> Self {
        Self { master }
    }
}

impl Read for PtyReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // With no limit there is no time for nothing to come in.
        self.read_until(buf, None)?
            .ok_or_else(|| io::Error::other("a read with no limit gave up waiting"))
    }
}

// Linux says a PTY whose program's end is closed cannot be read; a
// Mac says there is nothing more.
fn is_the_end(error: &io::Error) -> bool {
    error.raw_os_error() == Some(Errno::IO.raw_os_error())
}

fn hung_up(revents: PollFlags) -> bool {
    revents.intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL)
}

// Linux answers a write after hang-up with "would block", so the
// hang-up itself is what ends the write.
fn ended() -> io::Error {
    io::Error::from_raw_os_error(Errno::IO.raw_os_error())
}

// As `wait`, and None where the limit passed with nothing ready. A
// wait that a signal cuts short starts again with the whole limit:
// whoever asks counts its own time.
fn wait_within(
    master: &Master,
    ready: PollFlags,
    limit: Duration,
) -> io::Result<Option<PollFlags>> {
    let limit = Timespec::try_from(limit).map_err(io::Error::other)?;
    let mut fds = [PollFd::new(master, ready)];
    loop {
        match poll(&mut fds, Some(&limit)) {
            Ok(0) => return Ok(None),
            Ok(_) => return Ok(Some(fds[0].revents())),
            Err(Errno::INTR) => {}
            Err(errno) => return Err(errno.into()),
        }
    }
}

fn wait(master: &Master, ready: PollFlags) -> io::Result<PollFlags> {
    let mut fds = [PollFd::new(master, ready)];
    loop {
        match poll(&mut fds, None) {
            Ok(_) => return Ok(fds[0].revents()),
            Err(Errno::INTR) => {}
            Err(errno) => return Err(errno.into()),
        }
    }
}

impl Write for PtyWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut master: &Master = &self.master;
        loop {
            match master.write(buf) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    if hung_up(wait(master, PollFlags::OUT)?) {
                        return Err(ended());
                    }
                }
                written => return written,
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl fmt::Debug for PtyReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PtyReader").finish_non_exhaustive()
    }
}

impl fmt::Debug for PtyWriter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PtyWriter").finish_non_exhaustive()
    }
}
