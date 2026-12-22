// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use std::error::Error;

use flux_renderer::RenderError;

#[test]
fn a_failure_from_wgpu_is_kept_as_the_cause() {
    let error = RenderError::Device("out of memory".into());
    assert_eq!(error.to_string(), "the GPU would not open");
    let cause = error.source().expect("the cause is kept");
    assert_eq!(cause.to_string(), "out of memory");
}

#[test]
fn a_failure_found_by_flux_has_no_cause() {
    assert!(RenderError::NoFormat.source().is_none());
}
