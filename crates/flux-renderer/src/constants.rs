//! The renderer's fixed values.

/// Which GPU to ask for when a machine has two.
pub(crate) const POWER_PREFERENCE: wgpu::PowerPreference = wgpu::PowerPreference::HighPerformance;

/// How frames reach the screen: in step with the display, none torn.
pub(crate) const PRESENT_MODE: wgpu::PresentMode = wgpu::PresentMode::Fifo;

/// How many frames the GPU may queue ahead of the screen.
pub(crate) const MAX_FRAME_LATENCY: u32 = 2;

/// The name GPU tools (such as Xcode's frame capture) show for the
/// device.
pub(crate) const DEVICE_LABEL: &str = "flux device";

/// The name GPU tools show for the work that clears the window.
pub(crate) const CLEAR_LABEL: &str = "flux clear";
