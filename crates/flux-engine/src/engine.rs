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
pub(crate) struct Engine<W, R, C> {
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
    fn new(window: W, renderer: R, clock: C, state: State, saved: Saved) -> Self {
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

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use flux_config::Config;
    use flux_input::{Button, Input, Key, KeyInput, PointerShape, Press};
    use flux_keys::{Action, KeySpec, Keymap};
    use flux_math::{PixelSize, Point, Scale, Size};
    use flux_notices::SHOWN_FOR;
    use flux_theme::{DEFAULT_THEME, Theme, Themes};
    use flux_window::App as _;

    use super::Engine;
    use crate::constants::SAME_PRESS;
    use crate::fakes::{
        Asked, FakeClock, FakeRenderer, FakeSettings, FakeWindow, HalfItsSize, WindowRecord,
    };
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
        engine: Engine<FakeWindow, FakeRenderer, FakeClock>,
        window: Rc<WindowRecord>,
        // The moment the engine's clock says, which stays until set.
        clock: Rc<Cell<Instant>>,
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
        let (clock, moment) = FakeClock::new();
        Running {
            engine: Engine::new(window, renderer, clock, state(), saved),
            window: window_record,
            clock: moment,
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
                list: state().draw_list(&HalfItsSize, Instant::now()),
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
                    list: fitted.draw_list(&HalfItsSize, Instant::now()),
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

    // Three splits down: in a window this high the third is refused,
    // which is said on screen.
    fn refuse_a_split(running: &mut Running) {
        let chord = Keymap::defaults()
            .chord_for(Action::SplitDown)
            .unwrap_or_else(|| panic!("split down has no chord"));
        let KeySpec::Named(named) = chord.key else {
            panic!("the split chord is a named key");
        };
        running.engine.input(Input::Modifiers(chord.modifiers));
        for _ in 0..3_u8 {
            running.engine.input(Input::Key(KeyInput {
                logical: Key::Named(named),
                unmodified: Key::Named(named),
                text: None,
                press: Press::Pressed,
                repeat: false,
            }));
        }
    }

    const TOO_SMALL: &str = "the pane in focus is too small to split";

    // Whether the frame the engine draws now says a split was refused.
    fn draws_the_notice(running: &mut Running) -> bool {
        let _before = running.asked();
        running.engine.draw();
        running.asked().iter().any(|asked| match asked {
            Asked::Draw { list, .. } => list.texts().any(|text| text.content == TOO_SMALL),
            Asked::Resize(_) | Asked::EndResize | Asked::SetScale(_) => false,
        })
    }

    #[test]
    fn with_nothing_on_a_clock_the_engine_asks_for_no_waking_and_no_frame() {
        let mut running = running();
        assert_eq!(running.engine.before_sleep(), None);
        assert_eq!(running.window.redraws_asked.get(), 1, "only its first");
    }

    #[test]
    fn the_engine_asks_to_be_woken_when_a_notice_is_due_down_and_then_for_one_frame() {
        let mut running = running();
        let t0 = running.clock.get();
        refuse_a_split(&mut running);
        let frames = running.window.redraws_asked.get();
        assert_eq!(running.engine.before_sleep(), Some(t0 + SHOWN_FOR));
        running.clock.set(t0 + Duration::from_secs(3));
        assert_eq!(
            running.engine.before_sleep(),
            Some(t0 + SHOWN_FOR),
            "woken early by something else: the same moment"
        );
        assert_eq!(running.window.redraws_asked.get(), frames, "still up");
        running.clock.set(t0 + SHOWN_FOR);
        assert_eq!(
            running.engine.before_sleep(),
            None,
            "nothing more to wake for"
        );
        assert_eq!(running.window.redraws_asked.get(), frames + 1);
        assert_eq!(running.engine.before_sleep(), None);
        assert_eq!(running.window.redraws_asked.get(), frames + 1, "one frame");
    }

    #[test]
    fn an_input_and_a_frame_are_as_of_the_moment_the_clock_says() {
        let mut running = running();
        let t0 = running.clock.get();
        refuse_a_split(&mut running);
        assert!(draws_the_notice(&mut running));
        running.clock.set(t0 + Duration::from_secs(3));
        assert!(draws_the_notice(&mut running));
        running.clock.set(t0 + SHOWN_FOR);
        assert!(!draws_the_notice(&mut running), "its time is up");
    }

    #[test]
    fn the_engine_is_quitting_once_the_state_is() {
        let mut running = running();
        running.engine.input(Input::QuitRequested);
        assert!(running.engine.quitting());
    }

    // How many tabs the frame the engine draws now has rows for.
    fn rows_drawn(running: &mut Running) -> usize {
        let _before = running.asked();
        running.engine.draw();
        running
            .asked()
            .iter()
            .map(|asked| match asked {
                Asked::Draw { list, .. } => list.texts().filter(|text| text.content == "~").count(),
                Asked::Resize(_) | Asked::EndResize | Asked::SetScale(_) => 0,
            })
            .sum()
    }

    #[test]
    fn a_line_picked_in_the_menu_bar_runs_its_action_and_asks_for_a_frame() {
        let mut running = running();
        assert_eq!(rows_drawn(&mut running), 1);
        running.engine.pick(Action::NewTab);
        assert_eq!(running.window.redraws_asked.get(), 2);
        assert_eq!(rows_drawn(&mut running), 2);
        running.engine.pick(Action::Quit);
        assert!(running.engine.quitting());
    }

    // As an input does: macOS sends nothing but sizes while a window
    // is dragged to a new size, so a pick is the end of that.
    #[test]
    fn a_pick_ends_a_resize_before_it_does_anything_else() {
        let mut running = running();
        running.engine.resized(PixelSize {
            width: 2000,
            height: 1200,
        });
        let _resized = running.asked();
        running.engine.pick(Action::ToggleSidebar);
        assert_eq!(running.asked(), [Asked::EndResize]);
    }

    // The system may send one press of a chord as the key and as the
    // menu's pick. The engine hands the state the clock's moment
    // with each, so the state can tell one press from two.
    #[test]
    fn a_key_and_its_pick_at_one_moment_run_once_and_a_moment_later_twice() {
        let mut running = running();
        let chord = Keymap::defaults()
            .chord_for(Action::NewTab)
            .unwrap_or_else(|| panic!("new tab has no chord"));
        let KeySpec::Char(letter) = chord.key else {
            panic!("the new tab chord is a letter");
        };
        running.engine.input(Input::Modifiers(chord.modifiers));
        running.engine.input(Input::Key(KeyInput {
            logical: Key::Character(letter.to_string()),
            unmodified: Key::Character(letter.to_string()),
            text: None,
            press: Press::Pressed,
            repeat: false,
        }));
        running.engine.pick(Action::NewTab);
        assert_eq!(rows_drawn(&mut running), 2, "one press, one tab");
        assert_eq!(running.window.redraws_asked.get(), 2, "and one frame");
        running.clock.set(running.clock.get() + SAME_PRESS);
        running.engine.pick(Action::NewTab);
        assert_eq!(rows_drawn(&mut running), 3, "another press");
    }
}
