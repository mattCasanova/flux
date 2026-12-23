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

type Made = fn(Box<dyn Error + Send + Sync>) -> RenderError;

#[test]
fn each_failure_from_the_gpu_says_what_failed_and_keeps_why() {
    let failures: [(Made, &str); 4] = [
        (
            RenderError::Surface,
            "the window would not give the GPU a surface",
        ),
        (RenderError::Adapter, "no GPU Flux can use"),
        (RenderError::Device, "the GPU would not open"),
        (
            RenderError::Readback,
            "the frame could not be read back from the GPU",
        ),
    ];
    for (made, said) in failures {
        let error = made("out of memory".into());
        assert_eq!(error.to_string(), said);
        assert_eq!(
            error.source().map(ToString::to_string).as_deref(),
            Some("out of memory"),
            "{said}"
        );
    }
}

#[test]
fn each_failure_found_by_flux_says_what_is_wrong_and_has_no_cause() {
    for (error, said) in [
        (
            RenderError::NoFormat,
            "the GPU offers no pixel format for the window",
        ),
        (
            RenderError::NoAlphaMode,
            "the GPU offers no alpha mode for the window",
        ),
        (
            RenderError::CaptureSize {
                width: 9000,
                height: 600,
                limit: 8192,
            },
            "cannot capture a 9000x600 frame: this GPU allows 8192 pixels a side",
        ),
        (
            RenderError::CaptureFormat("Rgba16Float".to_owned()),
            "cannot capture a frame in Rgba16Float",
        ),
    ] {
        assert_eq!(error.to_string(), said);
        assert!(error.source().is_none(), "{said}");
    }
}
