pub(crate) const POWER_PREFERENCE: wgpu::PowerPreference = wgpu::PowerPreference::HighPerformance;
pub(crate) const PRESENT_MODE: wgpu::PresentMode = wgpu::PresentMode::Fifo;
pub(crate) const MAX_FRAME_LATENCY: u32 = 2;
pub(crate) const DEVICE_LABEL: &str = "flux device";
pub(crate) const FRAME_LABEL: &str = "flux frame";
pub(crate) const CAPTURE_LABEL: &str = "flux capture";
// No window to match: RGBA in the order a PNG wants, and not sRGB, for
// the same reason as the window's format.
pub(crate) const OFFSCREEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub(crate) const QUADS_LABEL: &str = "flux quads";
pub(crate) const QUAD_VERTEX_ENTRY: &str = "vs_main";
pub(crate) const QUAD_FRAGMENT_ENTRY: &str = "fs_main";
// Rects the buffer holds before it first grows.
pub(crate) const MIN_QUADS: u64 = 64;
// Glyphs rasterized so far, on the GPU: 16 MB, four bytes a pixel.
pub(crate) const ATLAS_SIZE: u16 = 2048;
pub(crate) const ATLAS_LABEL: &str = "flux glyph atlas";
pub(crate) const BYTES_PER_PIXEL: u32 = 4;
// Clear pixels kept around each glyph, so sampling one never reads its
// neighbor.
pub(crate) const GLYPH_PADDING: i32 = 1;
// A line's box is this many times its font's size: the old Flux's.
pub(crate) const LINE_SPACING: f32 = 1.3;
// macOS's own interface font, as the font list names it.
pub(crate) const MAC_UI_FAMILY: &str = ".SF NS";
