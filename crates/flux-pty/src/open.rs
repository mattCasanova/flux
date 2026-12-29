use std::io;

use pty_process::blocking::Pts;
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};

use crate::constants::{OPEN_AGAIN, OPEN_TRIES};
use crate::error::{StartError, io_error};
use crate::pty::Master;

pub(crate) fn open() -> Result<(Master, Pts), StartError> {
    let opened =
        again(|| pty_process::blocking::open().map_err(io_error)).map_err(StartError::NoPty)?;
    let (master, pts) = opened;
    waits_in_poll(&master).map_err(StartError::NoPty)?;
    Ok((master, pts))
}

// Linux leaves a write blocked in the kernel when the program ends
// with the PTY's buffer full, and after that end a write answers that
// it would block. The sides wait in poll, and a hang-up ends them.
fn waits_in_poll(master: &Master) -> io::Result<()> {
    let mut flags = fcntl_getfl(master).map_err(io::Error::from)?;
    flags |= OFlags::NONBLOCK;
    fcntl_setfl(master, flags).map_err(io::Error::from)
}

// An open that lost a race is opened again, as the kernel asked: a
// few times, as each new open may lose one too. Any other error,
// and the last of these, is the caller's.
fn again<T, O>(mut open: O) -> io::Result<T>
where
    O: FnMut() -> io::Result<T>,
{
    let mut lost = 0;
    loop {
        match open() {
            Err(error) if error.raw_os_error() == Some(OPEN_AGAIN) && lost + 1 < OPEN_TRIES => {
                lost += 1;
                log::debug!(
                    "another open took the PTY first: it is opened again (try {} of {OPEN_TRIES})",
                    lost + 1
                );
            }
            opened => return opened,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use flux_testlog::logged;
    use log::Level;

    use super::again;
    use crate::constants::{OPEN_AGAIN, OPEN_TRIES};

    // Loses the race as many times as it is told, then opens.
    fn opener(loses: u32, opens: &mut u32) -> impl FnMut() -> io::Result<&'static str> {
        move || {
            *opens += 1;
            if *opens <= loses {
                Err(io::Error::from_raw_os_error(OPEN_AGAIN))
            } else {
                Ok("a PTY")
            }
        }
    }

    #[test]
    fn an_open_that_lost_a_race_is_opened_again_and_said_at_debug() {
        let mut opens = 0;
        let (opened, lines) = logged(|| again(opener(2, &mut opens)));
        assert_eq!(opened.ok(), Some("a PTY"));
        assert_eq!(opens, 3);
        assert_eq!(
            lines,
            [
                (
                    Level::Debug,
                    "another open took the PTY first: it is opened again (try 2 of 8)".to_owned()
                ),
                (
                    Level::Debug,
                    "another open took the PTY first: it is opened again (try 3 of 8)".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn an_open_that_works_is_tried_once_and_says_nothing() {
        let mut opens = 0;
        let (opened, lines) = logged(|| again(opener(0, &mut opens)));
        assert_eq!(opened.ok(), Some("a PTY"));
        assert_eq!(opens, 1);
        assert!(lines.is_empty(), "{lines:?}");
    }

    #[test]
    fn an_open_that_loses_every_race_is_given_up_with_its_error() {
        let mut opens = 0;
        let opened = again(opener(u32::MAX, &mut opens));
        assert_eq!(
            opened.err().and_then(|error| error.raw_os_error()),
            Some(OPEN_AGAIN)
        );
        assert_eq!(opens, OPEN_TRIES);
    }

    #[test]
    fn an_open_that_failed_for_another_reason_is_not_tried_again() {
        let mut opens = 0_u32;
        let opened: io::Result<()> = again(|| {
            opens += 1;
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        });
        assert_eq!(
            opened.err().map(|error| error.kind()),
            Some(io::ErrorKind::PermissionDenied)
        );
        assert_eq!(opens, 1);
    }
}
