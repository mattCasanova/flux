use flux_renderer::Renderer;
use flux_views::Scale;
use flux_window::{App, Input, PixelSize, StartError, Window};

use crate::constants::{DEFAULT_KEYS, THEME};
use crate::keys::Keymap;
use crate::state::State;

// The state's link to the window and the GPU: it hands inputs on and
// draws what the state says, and decides nothing itself.
pub(crate) struct Engine {
    window: Window,
    renderer: Renderer,
    state: State,
}

impl Engine {
    pub(crate) fn start(window: Window) -> Result<Self, StartError> {
        let size = window.pixel_size();
        let renderer = Renderer::new(window.clone(), size.width, size.height)?;
        let home = std::env::home_dir();
        if home.is_none() {
            log::warn!("no home folder (HOME is not set): the first tab is called \"shell\"");
        }
        let state = State::new(size, Scale(window.scale()), Keymap::new(DEFAULT_KEYS), home);
        window.request_redraw();
        Ok(Self {
            window,
            renderer,
            state,
        })
    }
}

impl App for Engine {
    // Drawn before returning, not on a later redraw: while a window is
    // dragged to a new size, macOS stretches the last frame shown to
    // fit, and a frame of the old size wobbles.
    fn resized(&mut self, size: PixelSize) {
        self.state.resize(size);
        self.renderer.resize(size.width, size.height);
        self.draw();
    }

    fn input(&mut self, input: Input) {
        // Only at debug and below: once a shell runs, what is typed
        // includes passwords. Remove before the shell step.
        if matches!(input, Input::PointerMoved(_)) {
            log::trace!("input: {input:?}");
        } else {
            log::debug!("input: {input:?}");
        }
        if self.state.input(input) {
            self.window.request_redraw();
        }
    }

    fn draw(&mut self) {
        self.renderer
            .draw(THEME.background, &self.state.draw_list());
    }

    fn quitting(&self) -> bool {
        self.state.quitting()
    }
}
