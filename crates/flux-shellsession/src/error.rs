use std::io;
use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum StartError {
    // Its own, out of the PTY's error: whoever starts a shell falls
    // back to another folder on this one, and need not name the
    // PTY's crate to tell it from the rest. Shown as `{:?}` shows
    // it, as a folder's name can come from what a program printed.
    #[error("{0:?} is not a folder to start in")]
    NoFolder(PathBuf),
    #[error("the shell did not start")]
    Pty(#[source] flux_pty::StartError),
    #[error("no thread could be started for the shell")]
    NoThread(#[source] io::Error),
}

impl StartError {
    pub(crate) fn from_pty(error: flux_pty::StartError) -> Self {
        match error {
            flux_pty::StartError::NoFolder(folder) => Self::NoFolder(folder),
            other => Self::Pty(other),
        }
    }
}

#[derive(Debug, Error)]
pub enum ResizeError {
    // The screen has its new size, and the program was not told.
    #[error("the shell was not told its new size")]
    Pty(#[source] flux_pty::ResizeError),
    // Its reader panicked while it held the lock.
    #[error("the shell has stopped, and took no new size")]
    Stopped,
}
