use flux_config::Config;
use flux_input::{Input, PointerShape};
use flux_math::PixelSize;
use flux_renderer::Renderer;
use flux_theme::Themes;
use flux_window::{App, StartError, Window};

use crate::parts::{EngineRenderer, EngineWindow};
use crate::saved::Saved;
use crate::settings;
use crate::state::{State, WindowShape};

// The state's link to the window and the GPU: it hands inputs on and
// draws what the state says, and decides nothing itself. It meets
// both through traits (`parts.rs`), so it runs in a test with neither.
pub(crate) struct Engine<W, R> {
    window: W,
    renderer: R,
    state: State,
    // What the window was last told, so it is told only of a change.
    pointer_shape: PointerShape,
    saved: Saved,
}

impl Engine<Window, Renderer> {
    pub(crate) fn start(
        window: Window,
        config: &Config,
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
            settings::keymap(&config.keys),
            home,
            settings::theme(themes, config.theme.as_deref())?,
            config.sidebar,
        );
        Ok(Self::new(window, renderer, state, saved))
    }
}

impl<W: EngineWindow, R: EngineRenderer> Engine<W, R> {
    // Asks for its first frame: nothing has been drawn yet.
    fn new(window: W, renderer: R, state: State, saved: Saved) -> Self {
        window.request_redraw();
        Self {
            window,
            renderer,
            state,
            pointer_shape: PointerShape::default(),
            saved,
        }
    }
}

impl<W: EngineWindow, R: EngineRenderer> App for Engine<W, R> {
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
        if self.state.input(input, &self.renderer) {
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

    fn draw(&mut self) {
        let list = self.state.draw_list(&self.renderer);
        self.renderer.draw(self.state.theme().background, &list);
    }

    fn quitting(&self) -> bool {
        self.state.quitting()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    use flux_config::Config;
    use flux_input::{Button, Input, PointerShape, Press};
    use flux_keys::Keymap;
    use flux_math::{PixelSize, Point, Scale, Size};
    use flux_theme::{DEFAULT_THEME, Theme, Themes};
    use flux_window::App as _;

    use super::Engine;
    use crate::fakes::{Asked, FakeRenderer, FakeSettings, FakeWindow, HalfItsSize, WindowRecord};
    use crate::saved::Saved;
    use crate::state::{State, WindowShape};

    const SIZE: Size = Size::new(1000.0, 600.0);
    const ON_THE_FIRST_ROW: Point = Point::new(100.0, 80.0);
    const ON_THE_EDGE: Point = Point::new(231.0, 300.0);
    const IN_THE_MAIN_AREA: Point = Point::new(600.0, 300.0);
    const LEFT_PRESS: Input = Input::Button {
        button: Button::Left,
        press: Press::Pressed,
    };
    const LEFT_RELEASE: Input = Input::Button {
        button: Button::Left,
        press: Press::Released,
    };

    // An engine on stand-ins, and what each of them was asked.
    struct Running {
        engine: Engine<FakeWindow, FakeRenderer>,
        window: Rc<WindowRecord>,
        renderer: Rc<RefCell<Vec<Asked>>>,
        widths_saved: Rc<RefCell<Vec<f32>>>,
    }

    impl Running {
        // What the renderer was asked since the last look.
        fn asked(&self) -> Vec<Asked> {
            self.renderer.take()
        }
    }

    fn theme() -> Theme {
        Themes::built_in()
            .load(DEFAULT_THEME)
            .unwrap_or_else(|error| panic!("{error}"))
            .theme
    }

    fn state() -> State {
        State::new(
            WindowShape {
                size: SIZE,
                buttons_width: 78.0,
            },
            Keymap::defaults(),
            Some(PathBuf::from("/Users/someone")),
            theme(),
            Config::default().sidebar,
        )
    }

    fn running() -> Running {
        let (window, window_record) = FakeWindow::new(SIZE);
        let (renderer, asked) = FakeRenderer::new();
        let (settings, widths_saved) = FakeSettings::new();
        let saved = Saved::new(Some(Box::new(settings)), &Config::default());
        Running {
            engine: Engine::new(window, renderer, state(), saved),
            window: window_record,
            renderer: asked,
            widths_saved,
        }
    }

    #[test]
    fn a_new_engine_asks_for_its_first_frame_and_draws_nothing_yet() {
        let running = running();
        assert_eq!(running.window.redraws_asked.get(), 1);
        assert_eq!(running.asked(), []);
        assert_eq!(*running.window.pointers_shown.borrow(), []);
        assert!(!running.engine.quitting());
    }

    #[test]
    fn an_input_asks_for_a_frame_only_when_it_changes_what_is_drawn() {
        let mut running = running();
        running.engine.input(Input::PointerMoved(ON_THE_FIRST_ROW));
        assert_eq!(running.window.redraws_asked.get(), 2, "the row is marked");
        let along_the_row = Point::new(120.0, 85.0);
        running.engine.input(Input::PointerMoved(along_the_row));
        assert_eq!(running.window.redraws_asked.get(), 2, "the same row");
        let drawn = running.asked();
        assert!(
            !drawn
                .iter()
                .any(|asked| matches!(asked, Asked::Draw { .. })),
            "a frame is asked for, and drawn when the window says: {drawn:?}"
        );
    }

    #[test]
    fn a_draw_hands_the_renderer_the_themes_background_and_the_states_list() {
        let mut running = running();
        running.engine.draw();
        assert_eq!(
            running.asked(),
            [Asked::Draw {
                background: theme().background,
                list: state().draw_list(&HalfItsSize),
            }]
        );
    }

    // Drawn inside the resize, not on a later frame: a frame of the
    // old size would be stretched to fit meanwhile.
    #[test]
    fn a_resize_fits_the_renderer_and_the_state_and_draws_at_once() {
        let mut running = running();
        let smaller = Size::new(800.0, 500.0);
        running.window.size.set(smaller);
        running.engine.resized(PixelSize {
            width: 1600,
            height: 1000,
        });
        let mut fitted = state();
        fitted.resize(smaller);
        assert_eq!(
            running.asked(),
            [
                Asked::Resize(PixelSize {
                    width: 1600,
                    height: 1000,
                }),
                Asked::Draw {
                    background: theme().background,
                    list: fitted.draw_list(&HalfItsSize),
                },
            ]
        );
        assert_eq!(
            running.window.redraws_asked.get(),
            1,
            "no later frame asked"
        );
    }

    // winit does not say when a resize ends: the first input after one
    // is the end, before that input is anything else.
    #[test]
    fn every_input_ends_a_resize_before_it_does_anything_else() {
        let mut running = running();
        running.engine.resized(PixelSize {
            width: 2000,
            height: 1200,
        });
        let _resized = running.asked();
        running.engine.input(Input::PointerMoved(IN_THE_MAIN_AREA));
        assert_eq!(running.asked(), [Asked::EndResize]);
        running.engine.input(Input::Scale(Scale(1.0)));
        assert_eq!(
            running.asked(),
            [Asked::EndResize, Asked::SetScale(Scale(1.0))],
            "a new scale reaches the renderer"
        );
    }

    #[test]
    fn the_window_is_told_the_pointers_shape_only_when_it_changes() {
        let mut running = running();
        running.engine.input(Input::PointerMoved(IN_THE_MAIN_AREA));
        assert_eq!(
            *running.window.pointers_shown.borrow(),
            [],
            "an arrow already"
        );
        running.engine.input(Input::PointerMoved(ON_THE_EDGE));
        let along_the_edge = Point::new(231.0, 340.0);
        running.engine.input(Input::PointerMoved(along_the_edge));
        assert_eq!(
            *running.window.pointers_shown.borrow(),
            [PointerShape::SplitAcross]
        );
        running.engine.input(Input::PointerMoved(IN_THE_MAIN_AREA));
        assert_eq!(
            *running.window.pointers_shown.borrow(),
            [PointerShape::SplitAcross, PointerShape::Arrow]
        );
        assert_eq!(
            running.window.redraws_asked.get(),
            1,
            "the pointer's shape is the window's to show: no frame is asked for"
        );
    }

    #[test]
    fn a_width_dragged_to_is_saved_when_the_edge_is_let_go_and_not_on_the_way() {
        let mut running = running();
        running.engine.input(Input::PointerMoved(ON_THE_EDGE));
        running.engine.input(LEFT_PRESS);
        for x in [260.0, 290.0, 300.0] {
            running
                .engine
                .input(Input::PointerMoved(Point::new(x, 300.0)));
        }
        assert_eq!(*running.widths_saved.borrow(), [], "still held");
        running.engine.input(LEFT_RELEASE);
        assert_eq!(*running.widths_saved.borrow(), [300.0]);
        running.engine.input(Input::PointerMoved(IN_THE_MAIN_AREA));
        assert_eq!(*running.widths_saved.borrow(), [300.0], "saved once");
    }

    #[test]
    fn a_drag_cut_short_by_the_window_losing_the_keyboard_is_saved_too() {
        let mut running = running();
        running.engine.input(Input::PointerMoved(ON_THE_EDGE));
        running.engine.input(LEFT_PRESS);
        running
            .engine
            .input(Input::PointerMoved(Point::new(180.0, 300.0)));
        running.engine.input(Input::FocusLost);
        assert_eq!(*running.widths_saved.borrow(), [180.0]);
    }

    #[test]
    fn the_engine_is_quitting_once_the_state_is() {
        let mut running = running();
        running.engine.input(Input::QuitRequested);
        assert!(running.engine.quitting());
    }
}
