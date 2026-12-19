use flux_renderer::Renderer;
use flux_window::{App, Input, PixelSize, StartError, Window};

use crate::constants::CLEAR_COLOR;

pub(crate) struct Engine {
    window: Window,
    renderer: Renderer,
}

impl Engine {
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

    fn input(&mut self, input: Input) {
        // Only at debug and below: once a shell runs, what is typed
        // includes passwords. Remove before the shell step.
        if matches!(input, Input::PointerMoved(_)) {
            log::trace!("input: {input:?}");
        } else {
            log::debug!("input: {input:?}");
        }
    }

    fn draw(&mut self) {
        self.renderer.clear(CLEAR_COLOR);
    }
}
