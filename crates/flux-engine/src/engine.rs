//! The engine: Flux, as the window's loop sees it.

use flux_renderer::Renderer;
use flux_window::{App, PixelSize, StartError, Window};

use crate::constants::CLEAR_COLOR;

/// Everything Flux runs. For now, a window cleared to one color.
pub(crate) struct Engine {
    window: Window,
    renderer: Renderer,
}

impl Engine {
    /// Build the engine around its window, and ask for the first frame.
    pub(crate) fn start(window: Window) -> Result<Self, StartError> {
        let size = window.pixel_size();
        let renderer = Renderer::new(window.clone(), size.width, size.height)?;
        window.request_redraw();
        Ok(Self { window, renderer })
    }
}

impl App for Engine {
    fn resized(&mut self, size: PixelSize) {
        self.renderer.resize(size.width, size.height);
        self.window.request_redraw();
    }

    fn draw(&mut self) {
        self.renderer.clear(CLEAR_COLOR);
    }
}
