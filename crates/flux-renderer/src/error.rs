use std::error::Error;
use std::fmt;

type Cause = Box<dyn Error + Send + Sync>;

#[derive(Debug)]
pub enum RenderError {
    Surface(Cause),
    Adapter(Cause),
    Device(Cause),
    NoFormat,
    NoAlphaMode,
    CaptureSize { width: u32, height: u32, limit: u32 },
    CaptureFormat(String),
    Readback(Cause),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Surface(_) => f.write_str("the window would not give the GPU a surface"),
            Self::Adapter(_) => f.write_str("no GPU Flux can use"),
            Self::Device(_) => f.write_str("the GPU would not open"),
            Self::NoFormat => f.write_str("the GPU offers no pixel format for the window"),
            Self::NoAlphaMode => f.write_str("the GPU offers no alpha mode for the window"),
            Self::CaptureSize {
                width,
                height,
                limit,
            } => write!(
                f,
                "cannot capture a {width}x{height} frame: this GPU allows {limit} pixels a side"
            ),
            Self::CaptureFormat(format) => write!(f, "cannot capture a frame in {format}"),
            Self::Readback(_) => f.write_str("the frame could not be read back from the GPU"),
        }
    }
}

impl Error for RenderError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Surface(cause)
            | Self::Adapter(cause)
            | Self::Device(cause)
            | Self::Readback(cause) => Some(cause.as_ref()),
            Self::NoFormat
            | Self::NoAlphaMode
            | Self::CaptureSize { .. }
            | Self::CaptureFormat(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use super::RenderError;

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
}
