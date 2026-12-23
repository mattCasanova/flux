// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::error::Error;
use std::fmt;
use std::io;

use flux_log::{LogError, chain};

#[test]
fn a_folder_that_cannot_be_made_keeps_the_systems_reason() {
    let error = LogError::Folder {
        path: "/nowhere/flux".into(),
        cause: io::Error::from(io::ErrorKind::PermissionDenied),
    };
    assert_eq!(error.to_string(), "could not make the folder /nowhere/flux");
    let cause = error.source().expect("the cause is kept");
    assert_eq!(cause.to_string(), "permission denied");
}

#[derive(Debug)]
struct Failure {
    message: &'static str,
    cause: Option<Box<Self>>,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message)
    }
}

impl Error for Failure {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        let cause: &(dyn Error + 'static) = self.cause.as_deref()?;
        Some(cause)
    }
}

const fn failure(message: &'static str, cause: Option<Box<Failure>>) -> Failure {
    Failure { message, cause }
}

#[test]
fn each_cause_is_read_once_from_the_top() {
    let memory = failure("out of memory", None);
    let gpu = failure("the GPU would not open", Some(Box::new(memory)));
    let engine = failure("the engine would not start", Some(Box::new(gpu)));
    assert_eq!(
        chain(&engine),
        "the engine would not start: the GPU would not open: out of memory"
    );
}

#[test]
fn an_error_with_no_cause_is_its_own_chain() {
    assert_eq!(chain(&failure("no GPU", None)), "no GPU");
}

#[test]
fn a_level_that_is_not_text_is_said_as_it_was_read() {
    let error = LogError::LevelNotText("de\u{fffd}bug".to_owned());
    assert_eq!(error.to_string(), "RUST_LOG is not text: de\u{fffd}bug");
    assert!(error.source().is_none());
}

#[test]
fn a_logger_that_would_not_start_keeps_the_reason() {
    let error = LogError::Logger("the file is locked".into());
    assert_eq!(error.to_string(), "the log would not start");
    let cause = error.source().expect("the cause is kept");
    assert_eq!(cause.to_string(), "the file is locked");
}
