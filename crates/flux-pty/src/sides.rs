use std::fmt;
use std::io::{self, Read, Write};
use std::sync::Arc;

use rustix::event::{PollFd, PollFlags, poll};
use rustix::io::Errno;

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
}

impl PtyWriter {
    pub(crate) const fn new(master: Arc<Master>) -> Self {
        Self { master }
    }
}

impl Read for PtyReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut master: &Master = &self.master;
        loop {
            match master.read(buf) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    let revents = wait(master, PollFlags::IN)?;
                    if hung_up(revents) && !revents.contains(PollFlags::IN) {
                        return Ok(0);
                    }
                }
                Err(error) if is_the_end(&error) => return Ok(0),
                read => return read,
            }
        }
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
