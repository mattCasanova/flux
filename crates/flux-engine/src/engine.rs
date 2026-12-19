//! The engine: Flux, as the window's loop sees it.

use flux_window::{App, PixelSize, StartError, Window};

use crate::gpu::Gpu;

/// Everything Flux runs. For now, a white window.
pub(crate) struct Engine {
    window: Window,
    gpu: Gpu,
}

impl Engine {
    /// Build the engine around its window, and ask for the first frame.
    pub(crate) fn start(window: Window) -> Result<Self, StartError> {
        let gpu = Gpu::new(&window)?;
        window.request_redraw();
        Ok(Self { window, gpu })
    }
}

impl App for Engine {
    fn resized(&mut self, size: PixelSize) {
        self.gpu.resize(size);
        self.window.request_redraw();
    }

    fn draw(&mut self) {
        self.gpu.clear(wgpu::Color::WHITE);
    }
}
