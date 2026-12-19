pub(crate) const POWER_PREFERENCE: wgpu::PowerPreference = wgpu::PowerPreference::HighPerformance;
pub(crate) const PRESENT_MODE: wgpu::PresentMode = wgpu::PresentMode::Fifo;
pub(crate) const MAX_FRAME_LATENCY: u32 = 2;
pub(crate) const DEVICE_LABEL: &str = "flux device";
pub(crate) const FRAME_LABEL: &str = "flux frame";
pub(crate) const QUADS_LABEL: &str = "flux quads";
pub(crate) const QUAD_VERTEX_ENTRY: &str = "vs_main";
pub(crate) const QUAD_FRAGMENT_ENTRY: &str = "fs_main";
// Rects the buffer holds before it first grows.
pub(crate) const MIN_QUADS: u64 = 64;
