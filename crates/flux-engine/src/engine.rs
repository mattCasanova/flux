use std::path::Path;
use std::time::Instant;

use flux_config::Config;
use flux_input::{Input, PointerShape};
use flux_keys::{Action, Keymap};
use flux_math::{PixelSize, Rect};
use flux_renderer::Renderer;
use flux_window::{App, StartError, Waker, Window};

use crate::handed::Handed;
use crate::inbox::Inbox;
use crate::parts::{Clock, EngineRenderer, EngineWindow, Parts, SystemClock};
use crate::saved::Saved;
use crate::settings;
use crate::state::{State, StateStart, WindowShape};
use crate::terminal_font;
use crate::test_card::TestCards;
use crate::wake::Wake;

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
    // The same of the caret's area: none until there is a caret.
    caret_area: Option<Rect>,
    saved: Saved,
    inbox: Inbox,
}

impl Engine<Window, Renderer, SystemClock> {
    // `folder` is the settings folder, if anything names one.
    pub(crate) fn start(
        window: Window,
        waker: Waker,
        config: &Config,
        keymap: Keymap,
        folder: Option<&Path>,
    ) -> Result<Self, StartError> {
        let renderer = Renderer::new(
            window.clone(),
            window.pixel_size(),
            window.scale(),
            terminal_font::face(&config.font),
        )?;
        let terminal = terminal_font::font(&config.font);
        terminal_font::say(terminal, &renderer);
        let home = std::env::home_dir();
        if home.is_none() {
            log::warn!("no home folder (HOME is not set): the first tab is called \"shell\"");
        }
        let state = State::new(
            StateStart {
                window: WindowShape {
                    size: window.size(),
                    buttons_width: window.buttons_width(),
                },
                keymap,
                home,
                theme: settings::theme(&settings::themes(folder), config.theme.as_deref())?,
                sidebar: config.sidebar,
                padding: config.window.padding,
                terminal,
                // No real shell can be made yet: step T2b, the PTY,
                // puts its maker here.
                shells: Box::new(TestCards),
            },
            &renderer,
        );
        // Whatever a thread has to tell the engine wakes the window's
        // loop, and the thread never knows there is a window. A
        // `Wake` is `Clone`: what starts a thread later is handed
        // one made here.
        let (inbox, messenger) = Inbox::new(Wake::new(move || waker.wake()));
        let saved = Saved::new(settings::file_to_save_in(folder, messenger), config);
        let parts = Parts {
            window,
            renderer,
            clock: SystemClock,
        };
        Ok(Self::new(parts, state, saved, inbox))
    }
}

impl<W: EngineWindow, R: EngineRenderer, C: Clock> Engine<W, R, C> {
    // Asks for its first frame: nothing has been drawn yet.
    pub fn new(parts: Parts<W, R, C>, state: State, saved: Saved, inbox: Inbox) -> Self {
        parts.window.request_redraw();
        Self {
            window: parts.window,
            renderer: parts.renderer,
            clock: parts.clock,
            state,
            pointer_shape: PointerShape::default(),
            caret_area: None,
            saved,
            inbox,
        }
    }

    // What other threads have told since the last look goes to the
    // state, all as of one moment. With nothing told, nothing is
    // asked of the state at all: this runs before every sleep.
    fn take_news(&mut self) {
        let news = self.inbox.take();
        if news.is_empty() {
            return;
        }
        let now = self.clock.now();
        let mut changed = false;
        for told in news {
            log::debug!("told of {}", told.kind());
            let handed = Handed {
                text: &self.renderer,
                now,
            };
            changed |= self.state.hear(told, handed);
        }
        self.settle(changed);
    }

    // After the state has taken an input, a pick or news: a frame if what
    // is drawn changed, the settings file told what is at rest, and
    // the window told the pointer's shape and the caret's area if
    // either changed.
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
        // With no caret the window keeps the last: an input method
        // has nothing to compose into, and a caret that comes back
        // where it was need not be told again.
        let caret = self.state.caret_area(&self.renderer);
        if let Some(area) = caret
            && caret != self.caret_area
        {
            self.window.set_caret_area(area);
            self.caret_area = caret;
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
        self.state.resize(self.window.size(), &self.renderer);
        self.draw();
    }

    fn input(&mut self, input: Input) {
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
        let handed = Handed {
            text: &self.renderer,
            now: self.clock.now(),
        };
        let changed = self.state.input(input, handed);
        self.settle(changed);
    }

    // As an input is: it ends a resize, and the state is handed the
    // moment of it.
    fn pick(&mut self, action: Action) {
        log::debug!("picked in the menu bar: {action:?}");
        self.renderer.end_resize();
        let handed = Handed {
            text: &self.renderer,
            now: self.clock.now(),
        };
        let changed = self.state.pick(action, handed);
        self.settle(changed);
    }

    // Unlike an input, it does not end a resize: a wake is no doing
    // of the person's, and comes while the window is dragged to a
    // new size as at any other time.
    fn woken(&mut self) {
        self.take_news();
    }

    fn draw(&mut self) {
        let list = self.state.draw_list(Handed {
            text: &self.renderer,
            now: self.clock.now(),
        });
        self.renderer.draw(self.state.theme().background, &list);
    }

    // What the clock alone changed (a notice whose time is up) is
    // drawn, and the window is told the next moment it will change
    // something.
    fn before_sleep(&mut self) -> Option<Instant> {
        // Its own rule, whatever became of the wake: the engine does
        // not sleep on news it has not looked at.
        self.take_news();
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
