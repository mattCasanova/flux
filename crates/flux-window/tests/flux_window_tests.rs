// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::error::Error;

use flux_window::RunError;

#[test]
fn a_start_failure_keeps_the_engines_error_as_its_cause() {
    let error = RunError::Start("no GPU".into());
    assert_eq!(error.to_string(), "the engine would not start");
    let cause = error.source().expect("the cause is kept");
    assert_eq!(cause.to_string(), "no GPU");
}

#[test]
fn a_failure_from_winit_carries_its_message() {
    let error = RunError::Window("no display".to_owned());
    assert_eq!(error.to_string(), "the window would not open: no display");
    assert!(error.source().is_none());
}

#[test]
fn a_failure_of_the_event_loop_carries_its_message() {
    let error = RunError::EventLoop("no main thread".to_owned());
    assert_eq!(error.to_string(), "the event loop failed: no main thread");
    assert!(error.source().is_none());
}
