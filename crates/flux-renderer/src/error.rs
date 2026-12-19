//! Why the renderer could not be built.

use std::error::Error;
use std::fmt;

/// What wgpu said went wrong. Kept as the cause, so a log can show it.
type Cause = Box<dyn Error + Send + Sync>;

/// Why the renderer could not be built.
#[derive(Debug)]
pub enum RenderError {
    /// The window would not give the GPU a surface to draw on.
    Surface(Cause),
    /// No GPU can draw to the window.
    Adapter(Cause),
    /// The GPU would not open.
    Device(Cause),
    /// The GPU offers no pixel format for the window.
    NoFormat,
    /// The GPU offers no way to blend the window with the desktop.
    NoAlphaMode,
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Surface(_) => f.write_str("the window would not give the GPU a surface"),
            Self::Adapter(_) => f.write_str("no GPU can draw to the window"),
            Self::Device(_) => f.write_str("the GPU would not open"),
            Self::NoFormat => f.write_str("the GPU offers no pixel format for the window"),
            Self::NoAlphaMode => f.write_str("the GPU offers no alpha mode for the window"),
        }
    }
}

impl Error for RenderError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Surface(cause) | Self::Adapter(cause) | Self::Device(cause) => {
                Some(cause.as_ref())
            }
            Self::NoFormat | Self::NoAlphaMode => None,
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
