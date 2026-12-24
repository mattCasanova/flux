use std::fmt::Display;
use std::io::ErrorKind;

use thiserror::Error;

// What is wrong with a file of a person's history. It names no file and no
// folder, so it may be said in the log as it is.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub(crate) enum Fault {
    #[error("is no plain file, and is not read")]
    NotAFile,
    #[error("cannot be read: {0}")]
    System(ErrorKind),
}

// Each fault is said once, as one is there again at every read.
#[derive(Debug, Default)]
pub(crate) struct Said(Vec<String>);

impl Said {
    pub(crate) fn once(&mut self, fault: &dyn Display) {
        let fault = fault.to_string();
        if !self.0.contains(&fault) {
            log::warn!("{fault} (said once)");
            self.0.push(fault);
        }
    }
}
