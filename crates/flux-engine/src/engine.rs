use std::time::Instant;

use flux_config::Config;
use flux_input::{Input, PointerShape};
use flux_keys::{Action, Keymap};
use flux_math::PixelSize;
use flux_renderer::Renderer;
use flux_theme::Themes;
use flux_window::{App, StartError, Window};

use crate::parts::{Clock, EngineRenderer, EngineWindow, SystemClock};
use crate::saved::Saved;
use crate::settings;
use crate::state::{State, WindowShape};

// The state's link to the window and the GPU: it hands inputs on and
// draws what the state says, and decides nothing itself. It meets
// both through traits (`parts.rs`), so it runs in a test with neither.
// It alone reads the clock, and hands the state the moment.
#[derive(Debug)]
pub struct Engine<W, R, C> {
    window: W,
    renderer: R,
    clock: C,
    state: State,
    // What the window was last told, so it is told only of a change.
    pointer_shape: PointerShape,
    saved: Saved,
}

impl Engine<Window, Renderer, SystemClock> {
    pub(crate) fn start(
        window: Window,
        config: &Config,
        keymap: Keymap,
        themes: &Themes,
        saved: Saved,
    ) -> Result<Self, StartError> {
        let renderer = Renderer::new(window.clone(), window.pixel_size(), window.scale())?;
        let home = std::env::home_dir();
        if home.is_none() {
            log::warn!("no home folder (HOME is not set): the first tab is called \"shell\"");
        }
        let state = State::new(
            WindowShape {
                size: window.size(),
                buttons_width: window.buttons_width(),
            },
            keymap,
            home,
            settings::theme(themes, config.theme.as_deref())?,
            config.sidebar,
        );
        Ok(Self::new(window, renderer, SystemClock, state, saved))
    }
}

impl<W: EngineWindow, R: EngineRenderer, C: Clock> Engine<W, R, C> {
    // Asks for its first frame: nothing has been drawn yet.
    pub fn new(window: W, renderer: R, clock: C, state: State, saved: Saved) -> Self {
        window.request_redraw();
        Self {
            window,
            renderer,
            clock,
            state,
            pointer_shape: PointerShape::default(),
            saved,
        }
    }

    // After the state has taken an input or a pick: a frame if what
    // is drawn changed, the settings file told what is at rest, and
    // the window told the pointer's shape if that changed.
    fn settle(&mut self, changed: bool) {
        if changed {
            self.window.request_redraw();
        }
        if let Some(width) = self.state.sidebar_width_at_rest() {
            self.saved.keep_sidebar_width(width);
        }
        let shape = self.state.pointer_shape(&self.renderer);
        if shape != self.pointer_shape {
            self.window.set_pointer(shape);
            self.pointer_shape = shape;
        }
    }
}

impl<W: EngineWindow, R: EngineRenderer, C: Clock> App for Engine<W, R, C> {
    // Drawn before returning, not on a later redraw: while a window is
    // dragged to a new size, macOS stretches the last frame shown to
    // fit, and a frame of the old size wobbles. From here until the
    // next input the renderer shows each frame in step with the
    // window's size.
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
        // winit does not say when a window stops being dragged to a
        // new size. While it is, macOS sends nothing but the sizes,
        // so the first input after one is the end of it; and a key is
        // an input, so no typed frame waits on the window's step.
        self.renderer.end_resize();
        if let Input::Scale(scale) = input {
            self.renderer.set_scale(scale);
        }
        let changed = self.state.input(input, &self.renderer, self.clock.now());
        self.settle(changed);
    }

    // As an input is: it ends a resize, and the state is handed the
    // moment of it.
    fn pick(&mut self, action: Action) {
        log::debug!("picked in the menu bar: {action:?}");
        self.renderer.end_resize();
        let changed = self.state.pick(action, self.clock.now());
        self.settle(changed);
    }

    fn draw(&mut self) {
        let list = self.state.draw_list(&self.renderer, self.clock.now());
        self.renderer.draw(self.state.theme().background, &list);
    }

    // What the clock alone changed (a notice whose time is up) is
    // drawn, and the window is told the next moment it will change
    // something.
    fn before_sleep(&mut self) -> Option<Instant> {
        let now = self.clock.now();
        if self.state.tick(now) {
            self.window.request_redraw();
        }
        self.state.next_wake(now)
    }

    fn quitting(&self) -> bool {
        self.state.quitting()
    }
}
