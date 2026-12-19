//! The window, as the engine sees it.

use std::sync::Arc;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

/// A size in pixels, the unit the GPU draws in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelSize {
    /// Width, in pixels.
    pub width: u32,
    /// Height, in pixels.
    pub height: u32,
}

impl PixelSize {
    pub(crate) const fn from_physical(size: winit::dpi::PhysicalSize<u32>) -> Self {
        Self {
            width: size.width,
            height: size.height,
        }
    }
}

/// The program's window. Every clone is the same window: the GPU
/// keeps one to draw into.
#[derive(Clone, Debug)]
pub struct Window {
    inner: Arc<winit::window::Window>,
}

impl Window {
    pub(crate) fn new(inner: winit::window::Window) -> Self {
        Self {
            inner: Arc::new(inner),
        }
    }

    /// The window's size in pixels, the size the GPU draws at.
    #[must_use]
    pub fn pixel_size(&self) -> PixelSize {
        PixelSize::from_physical(self.inner.inner_size())
    }

    /// Ask for a frame. The loop calls [`crate::App::draw`] soon after;
    /// several asks before then make one frame.
    pub fn request_redraw(&self) {
        self.inner.request_redraw();
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.inner.window_handle()
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.inner.display_handle()
    }
}
