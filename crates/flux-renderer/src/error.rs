use std::error::Error;

type Cause = Box<dyn Error + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("the window would not give the GPU a surface")]
    Surface(#[source] Cause),
    #[error("no GPU Flux can use")]
    Adapter(#[source] Cause),
    #[error("the GPU would not open")]
    Device(#[source] Cause),
    #[error("the GPU offers no pixel format for the window")]
    NoFormat,
    #[error("the GPU offers no alpha mode for the window")]
    NoAlphaMode,
    #[error("cannot capture a {width}x{height} frame: this GPU allows {limit} pixels a side")]
    CaptureSize { width: u32, height: u32, limit: u32 },
    #[error("cannot capture a frame in {0}")]
    CaptureFormat(String),
    #[error("the frame could not be read back from the GPU")]
    Readback(#[source] Cause),
}
