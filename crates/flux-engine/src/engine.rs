use flux_input::Input;
use flux_keys::Keymap;
use flux_math::PixelSize;
use flux_renderer::Renderer;
use flux_theme::{DEFAULT_THEME, Theme, ThemeError};
use flux_window::{App, StartError, Window};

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
        let renderer = Renderer::new(window.clone(), window.pixel_size(), window.scale())?;
        let home = std::env::home_dir();
        if home.is_none() {
            log::warn!("no home folder (HOME is not set): the first tab is called \"shell\"");
        }
        let state = State::new(window.size(), Keymap::defaults(), home, default_theme()?);
        window.request_redraw();
        Ok(Self {
            window,
            renderer,
            state,
        })
    }
}

// Until the settings file names one (`[theme] name`).
fn default_theme() -> Result<Theme, ThemeError> {
    let loaded = flux_theme::built_in(DEFAULT_THEME)?;
    // A built-in theme with a problem is a bug the theme tests catch
    // first; it still loads, with the rest of its colors.
    for problem in &loaded.problems {
        log::error!("built-in theme {DEFAULT_THEME}: {problem}");
    }
    log::info!("theme: {}", loaded.title);
    Ok(loaded.theme)
}

impl App for Engine {
    // Drawn before returning, not on a later redraw: while a window is
    // dragged to a new size, macOS stretches the last frame shown to
    // fit, and a frame of the old size wobbles.
    fn resized(&mut self, size: PixelSize) {
        self.renderer.resize(size);
        self.state.resize(self.window.size());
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
        if let Input::Scale(scale) = input {
            self.renderer.set_scale(scale);
        }
        if self.state.input(input) {
            self.window.request_redraw();
        }
    }

    fn draw(&mut self) {
        self.renderer
            .draw(self.state.theme().background, &self.state.draw_list());
    }

    fn quitting(&self) -> bool {
        self.state.quitting()
    }
}
