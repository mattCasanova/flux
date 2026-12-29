use std::fmt;
use std::process::Child;
use std::sync::Arc;

use rustix::termios::{LocalModes, tcgetattr};

use crate::child::hang_up;
use crate::error::{ModesError, ResizeError, io_error};
use crate::size::PtySize;

pub(crate) type Master = pty_process::blocking::Pty;

// One PTY with a program running on it. Dropping it hangs the
// program up, as closing a terminal's window does.
//
// The program is held here and nowhere else, so nothing else can
// reap it: for as long as this lives its process id is its own, and
// a signal sent to that id reaches no other process.
pub struct Pty {
    master: Arc<Master>,
    // None only once it has been handed to the drop.
    child: Option<Child>,
}

impl Pty {
    pub(crate) const fn new(master: Arc<Master>, child: Child) -> Self {
        Self {
            master,
            child: Some(child),
        }
    }

    // The program is sent the signal that says its window changed
    // size, by the system.
    pub fn resize(&self, size: PtySize) -> Result<(), ResizeError> {
        self.master
            .resize(size.told())
            .map_err(|error| ResizeError(io_error(error)))
    }

    // Whether the program in front reads keys as they are pressed: its
    // terminal hands it no whole lines, or echoes nothing. An editor, a
    // prompt that edits its own line and an agent set it so, and a
    // compiler does not. The old Flux's test.
    pub fn reads_keys(&self) -> Result<bool, ModesError> {
        let modes = self.local_modes()?;
        Ok(!modes.contains(LocalModes::ICANON) || !modes.contains(LocalModes::ECHO))
    }

    // Whether the program reads a line and echoes nothing, as a password
    // prompt does. A line editor turns canonical mode off, so it is not
    // this.
    pub fn asks_for_a_line(&self) -> Result<bool, ModesError> {
        let modes = self.local_modes()?;
        Ok(modes.contains(LocalModes::ICANON) && !modes.contains(LocalModes::ECHO))
    }

    fn local_modes(&self) -> Result<LocalModes, ModesError> {
        Ok(tcgetattr(self.master.as_ref())
            .map_err(|errno| ModesError(errno.into()))?
            .local_modes)
    }
}

// Closing this end is not enough to hang the program up: whoever
// reads the PTY holds it open too, and waits in a read that only
// the program's end can finish. So the program is told by a signal,
// and that read then ends by itself.
impl Drop for Pty {
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            hang_up(child);
        }
    }
}

impl fmt::Debug for Pty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pty").finish_non_exhaustive()
    }
}
