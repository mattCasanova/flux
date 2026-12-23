use std::fmt;
use std::process::Child;
use std::sync::Arc;

use crate::child::hang_up;
use crate::error::{ResizeError, io_error};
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
