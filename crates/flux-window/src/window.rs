use std::sync::Arc;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelSize {
    pub width: u32,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointSize {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug)]
pub struct Window {
    // Shared: the renderer's surface keeps a clone, so the window outlives it.
    inner: Arc<winit::window::Window>,
}

impl Window {
    pub(crate) fn new(inner: winit::window::Window) -> Self {
        Self {
            inner: Arc::new(inner),
        }
    }

    #[must_use]
    pub fn pixel_size(&self) -> PixelSize {
        PixelSize::from_physical(self.inner.inner_size())
    }

    // Pixels to a point: 2.0 on a Retina screen.
    #[must_use]
    pub fn scale(&self) -> f64 {
        self.inner.scale_factor()
    }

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
