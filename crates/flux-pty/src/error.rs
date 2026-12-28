use std::io;
use std::path::PathBuf;

use thiserror::Error;

// A path is shown as `{:?}` shows it: a folder's name can come from
// what a program printed, and its control characters have no place
// in a log or on screen.
#[derive(Debug, Error)]
pub enum StartError {
    // Gone, or not to be entered. Said before anything is opened:
    // left to the system, a start in a folder that is gone fails as a
    // program that is not there does.
    #[error("{0:?} is not a folder to start in")]
    NoFolder(PathBuf),
    // A Mac allows about 511 at once (`kern.tty.ptmx_max`).
    #[error("no PTY could be opened")]
    NoPty(#[source] io::Error),
    #[error("the PTY did not take its size")]
    NoSize(#[source] io::Error),
    #[error("there is no program {0:?}")]
    NoProgram(PathBuf),
    #[error("{program:?} did not start")]
    NotStarted {
        program: PathBuf,
        #[source]
        cause: io::Error,
    },
}

#[derive(Debug, Error)]
#[error("the PTY did not take its new size")]
pub struct ResizeError(#[source] pub(crate) io::Error);

#[derive(Debug, Error)]
#[error("the PTY did not say how its program reads keys")]
pub struct ModesError(#[source] pub(crate) io::Error);

// The library's error is one of these two inside, and its own type
// stays in this crate.
pub(crate) fn io_error(error: pty_process::Error) -> io::Error {
    match error {
        pty_process::Error::Io(error) => error,
        pty_process::Error::Rustix(errno) => io::Error::from(errno),
    }
}
