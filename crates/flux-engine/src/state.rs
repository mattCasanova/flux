use std::path::PathBuf;

use flux_config::Sidebar;
use flux_input::{Button, Input, Modifiers, Press};
use flux_keys::{Action, Keymap};
use flux_math::{Point, Rect, Size};
use flux_renderer::{DrawList, Measure};
use flux_theme::Theme;
use flux_views::{Context, Root, View};

use crate::pane::Pane;

// What the views need of the window: its size, and how much of its
// top left the system's own buttons cover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WindowShape {
    pub(crate) size: Size,
    pub(crate) buttons_width: f32,
}

// Everything Flux knows, with no window and no GPU, so a test drives
// it the way the window does: inputs in, a draw list out.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct State {
    window: WindowShape,
    pointer: Option<Point>,
    modifiers: Modifiers,
    keymap: Keymap,
    home: Option<PathBuf>,
    // One tab with one pane until steps 12 and 13.
    pane: Pane,
    theme: Theme,
    sidebar_shown: bool,
    sidebar_width: f32,
    quitting: bool,
}

impl State {
    // The first pane starts at home, as the old Flux's shell did.
    pub(crate) fn new(
        window: WindowShape,
        keymap: Keymap,
        home: Option<PathBuf>,
        theme: Theme,
        sidebar: Sidebar,
    ) -> Self {
        Self {
            window,
            pointer: None,
            modifiers: Modifiers::default(),
            keymap,
            pane: Pane::new(home.clone()),
            home,
            theme,
            sidebar_shown: sidebar.shown,
            sidebar_width: sidebar.width,
            quitting: false,
        }
    }

    pub(crate) const fn theme(&self) -> &Theme {
        &self.theme
    }

    pub(crate) const fn resize(&mut self, size: Size) {
        self.window.size = size;
    }

    // True when what is drawn has changed. `text` measures for the
    // layout, here as in `draw_list`, so a click lands on what is drawn.
    #[must_use]
    pub(crate) fn input(&mut self, input: Input, text: &dyn Measure) -> bool {
        match input {
            Input::Key(key) => self
                .keymap
                .action_for(&key, self.modifiers)
                .map(|action| self.run(action))
                .is_some(),
            Input::Modifiers(modifiers) => {
                self.modifiers = modifiers;
                false
            }
            Input::PointerMoved(point) => self.point(Some(point), text),
            Input::PointerLeft => self.point(None, text),
            Input::Button {
                button: Button::Left,
                press: Press::Pressed,
            } => self.click(text),
            // A new scale: the layout is in points and stays, and the
            // renderer draws it again at the new size. Shown: macOS gives
            // no frame to draw into until the window is on screen, so the
            // first frames at launch are lost, and it is drawn again.
            Input::Scale(_) | Input::Shown => true,
            Input::QuitRequested => {
                self.quit();
                false
            }
            Input::Button { .. }
            | Input::Wheel(_)
            | Input::FocusGained
            | Input::FocusLost
            | Input::Hidden => false,
        }
    }

    // Every way to do something ends here: a key, a click, and later
    // the menu and the command palette.
    pub(crate) fn run(&mut self, action: Action) {
        log::debug!("action: {action:?}");
        match action {
            Action::ToggleSidebar => self.sidebar_shown = !self.sidebar_shown,
            // One tab with one pane until tabs and panes come (steps 12
            // and 13): this pane is the last, and closing the last pane
            // of the last tab quits.
            Action::ClosePane => self.quit(),
        }
    }

    pub(crate) const fn quitting(&self) -> bool {
        self.quitting
    }

    // Every way out comes through here, so this is where Flux will ask
    // first while a program runs.
    fn quit(&mut self) {
        log::info!("quitting");
        self.quitting = true;
    }

    pub(crate) fn draw_list(&self, text: &dyn Measure) -> DrawList {
        let title = self.title();
        let mut list = DrawList::new();
        self.root(&title)
            .draw(self.bounds(), self.context(text), &mut list);
        list
    }

    fn click(&mut self, text: &dyn Measure) -> bool {
        self.under_the_pointer(text)
            .map(|action| self.run(action))
            .is_some()
    }

    // What a click would run is what the views mark under the pointer,
    // so the pointer coming onto it or off it is all that redraws.
    fn point(&mut self, pointer: Option<Point>, text: &dyn Measure) -> bool {
        let before = self.under_the_pointer(text);
        self.pointer = pointer;
        self.under_the_pointer(text) != before
    }

    fn under_the_pointer(&self, text: &dyn Measure) -> Option<Action> {
        let at = self.pointer?;
        let title = self.title();
        self.root(&title)
            .click(self.bounds(), self.context(text), at)
    }

    fn title(&self) -> String {
        self.pane.title(self.home.as_deref())
    }

    const fn root<'a>(&self, title: &'a str) -> Root<'a> {
        Root {
            sidebar_shown: self.sidebar_shown,
            sidebar_width: self.sidebar_width,
            window_buttons_width: self.window.buttons_width,
            title,
        }
    }

    const fn context<'a>(&'a self, text: &'a dyn Measure) -> Context<'a> {
        Context {
            theme: &self.theme,
            pointer: self.pointer,
            keymap: &self.keymap,
            text,
        }
    }

    const fn bounds(&self) -> Rect {
        Rect {
            origin: Point::new(0.0, 0.0),
            size: self.window.size,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use flux_config::{Config, Sidebar};
    use flux_input::{Button, Input, Key, KeyInput, Modifiers, Press};
    use flux_keys::{Action, Chord, KeySpec, Keymap};
    use flux_math::{Point, Rect, Scale, Size};
    use flux_renderer::{DrawList, Font, Measure};
    use flux_theme::{DEFAULT_THEME, Theme, Themes};
    use flux_types::Color;

    use super::{State, WindowShape};

    const HOME: &str = "/Users/someone";
    // A Mac's: its three buttons cover the title bar's first 78 points.
    const WINDOW: WindowShape = WindowShape {
        size: Size::new(1000.0, 600.0),
        buttons_width: 78.0,
    };
    const ON_THE_BUTTON: Point = Point::new(90.0, 17.0);
    const ON_THE_WINDOWS_BUTTONS: Point = Point::new(20.0, 17.0);
    const IN_THE_MAIN_AREA: Point = Point::new(600.0, 300.0);
    const WASH: Rect = Rect::new(78.0, 3.0, 28.0, 28.0);

    // Made up, so these tests need no font: each character is as wide
    // as half the font's size.
    #[derive(Clone, Copy, Debug)]
    struct HalfItsSize;

    impl Measure for HalfItsSize {
        fn width(&self, content: &str, font: Font) -> f32 {
            let count = u16::try_from(content.chars().count()).unwrap_or(u16::MAX);
            f32::from(count) * font.size / 2.0
        }
    }

    impl State {
        fn given(&mut self, input: Input) -> bool {
            self.input(input, &HalfItsSize)
        }

        fn drawn(&self) -> DrawList {
            self.draw_list(&HalfItsSize)
        }
    }

    fn said(state: &State) -> Vec<String> {
        state
            .drawn()
            .texts()
            .map(|text| text.content.clone())
            .collect()
    }

    fn flux() -> State {
        with_sidebar(Config::default().sidebar)
    }

    fn with_sidebar(sidebar: Sidebar) -> State {
        State::new(
            WINDOW,
            Keymap::defaults(),
            Some(PathBuf::from(HOME)),
            theme(),
            sidebar,
        )
    }

    fn theme() -> Theme {
        Themes::built_in()
            .load(DEFAULT_THEME)
            .unwrap_or_else(|error| panic!("{error}"))
            .theme
    }

    // Cmd+B on a Mac, Ctrl+Shift+B on Linux: the chord the keymap shows.
    fn chord_of(action: Action) -> Chord {
        Keymap::defaults()
            .chord_for(action)
            .unwrap_or_else(|| panic!("{action:?} has no chord"))
    }

    fn press(state: &mut State, chord: Chord) -> bool {
        let KeySpec::Char(letter) = chord.key else {
            panic!("these tests press letters, not {chord:?}");
        };
        assert!(
            !state.given(Input::Modifiers(chord.modifiers)),
            "a modifier alone draws nothing"
        );
        state.given(Input::Key(KeyInput {
            logical: Key::Character(letter.to_string()),
            unmodified: Key::Character(letter.to_string()),
            text: None,
            press: Press::Pressed,
            repeat: false,
        }))
    }

    fn click(state: &mut State, at: Point) -> bool {
        let _redrawn = state.given(Input::PointerMoved(at));
        state.given(Input::Button {
            button: Button::Left,
            press: Press::Pressed,
        })
    }

    fn hidden() -> State {
        with_sidebar(Sidebar {
            shown: false,
            ..Config::default().sidebar
        })
    }

    // The marks behind icon buttons, told from a tooltip's box by
    // their color: the icon's own, thin.
    fn washes(state: &State) -> Vec<Rect> {
        let wash = state.theme.ui.tab_text.with_alpha(0.18);
        state
            .drawn()
            .rects()
            .filter(|&(_, color)| color == wash)
            .map(|(rect, _)| rect)
            .collect()
    }

    fn sidebar_drawn(state: &State) -> Option<Rect> {
        state
            .drawn()
            .rects()
            .find(|&(_, color)| color == state.theme.ui.tab_bg)
            .map(|(rect, _)| rect)
    }

    #[test]
    fn flux_opens_with_the_sidebar_shown() {
        assert_eq!(
            sidebar_drawn(&flux()),
            Some(Rect::new(0.0, 34.0, 230.0, 566.0))
        );
    }

    #[test]
    fn the_sidebar_opens_as_the_settings_say() {
        let mut state = with_sidebar(Sidebar {
            shown: false,
            width: 269.0,
        });
        assert_eq!(sidebar_drawn(&state), None);
        state.run(Action::ToggleSidebar);
        assert_eq!(
            sidebar_drawn(&state),
            Some(Rect::new(0.0, 34.0, 269.0, 566.0))
        );
    }

    #[test]
    fn running_toggle_sidebar_hides_it_then_shows_it() {
        let mut state = flux();
        state.run(Action::ToggleSidebar);
        assert_eq!(sidebar_drawn(&state), None);
        state.run(Action::ToggleSidebar);
        assert!(sidebar_drawn(&state).is_some());
    }

    #[test]
    fn the_sidebar_chord_runs_toggle_sidebar() {
        let mut state = flux();
        assert!(press(&mut state, chord_of(Action::ToggleSidebar)));
        assert_eq!(sidebar_drawn(&state), None);
    }

    #[test]
    fn b_alone_is_typing_and_changes_nothing() {
        let mut state = flux();
        assert!(!press(
            &mut state,
            Chord::new(Modifiers::default(), KeySpec::Char('b'))
        ));
        assert!(sidebar_drawn(&state).is_some());
    }

    #[test]
    fn a_click_on_the_button_runs_toggle_sidebar_both_ways() {
        let mut state = flux();
        assert!(click(&mut state, ON_THE_BUTTON));
        assert_eq!(sidebar_drawn(&state), None);
        assert!(click(&mut state, ON_THE_BUTTON));
        assert!(sidebar_drawn(&state).is_some());
    }

    #[test]
    fn a_click_in_the_main_area_changes_nothing() {
        let mut state = flux();
        assert!(!click(&mut state, IN_THE_MAIN_AREA));
        assert!(sidebar_drawn(&state).is_some());
    }

    #[test]
    fn the_button_is_where_the_window_says_its_own_buttons_end() {
        let mut state = flux();
        assert!(!click(&mut state, ON_THE_WINDOWS_BUTTONS));
        assert!(sidebar_drawn(&state).is_some());

        let mut elsewhere = State::new(
            WindowShape {
                buttons_width: 0.0,
                ..WINDOW
            },
            Keymap::defaults(),
            Some(PathBuf::from(HOME)),
            theme(),
            Config::default().sidebar,
        );
        assert!(click(&mut elsewhere, ON_THE_WINDOWS_BUTTONS));
        assert_eq!(sidebar_drawn(&elsewhere), None);
    }

    #[test]
    fn the_pointer_coming_onto_the_button_redraws_it_marked() {
        let mut state = hidden();
        assert_eq!(washes(&state), []);
        assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
        assert_eq!(washes(&state), [WASH]);
    }

    #[test]
    fn the_pointer_moving_on_the_button_draws_nothing_new() {
        let mut state = hidden();
        assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
        assert!(!state.given(Input::PointerMoved(Point::new(95.0, 20.0))));
        assert_eq!(washes(&state), [WASH]);
    }

    #[test]
    fn the_pointer_going_off_the_button_redraws_it_bare() {
        let mut state = hidden();
        assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
        assert!(state.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
        assert_eq!(washes(&state), []);
    }

    #[test]
    fn the_pointer_leaving_the_window_from_the_button_redraws_it_bare() {
        let mut state = hidden();
        assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
        assert!(state.given(Input::PointerLeft));
        assert_eq!(washes(&state), []);
    }

    #[test]
    fn the_pointer_moving_anywhere_else_draws_nothing() {
        let mut state = hidden();
        assert!(!state.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
        assert!(!state.given(Input::PointerMoved(Point::new(700.0, 17.0))));
        assert!(!state.given(Input::PointerLeft));
        assert_eq!(washes(&state), []);
    }

    #[test]
    fn the_pointer_on_the_button_shows_its_tooltip_with_the_keys_at_once() {
        let mut state = hidden();
        assert_eq!(said(&state), [""; 0]);
        assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
        assert_eq!(
            said(&state),
            [
                "Toggle sidebar",
                &chord_of(Action::ToggleSidebar).to_symbols()
            ]
        );
        assert!(state.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
        assert_eq!(said(&state), [""; 0]);
    }

    #[test]
    fn the_tooltip_shows_a_remapped_key() {
        let e = Chord::new(
            chord_of(Action::ToggleSidebar).modifiers,
            KeySpec::Char('e'),
        );
        let mut state = State::new(
            WINDOW,
            Keymap::new(&[(Action::ToggleSidebar, e)]),
            Some(PathBuf::from(HOME)),
            theme(),
            Sidebar {
                shown: false,
                ..Config::default().sidebar
            },
        );
        assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
        assert_eq!(said(&state), ["Toggle sidebar", &e.to_symbols()]);
    }

    #[test]
    fn the_button_is_marked_while_the_sidebar_is_shown() {
        let mut state = flux();
        assert_eq!(washes(&state), [WASH]);
        state.run(Action::ToggleSidebar);
        assert_eq!(washes(&state), []);
    }

    // The pointer is still on the button, so the mark stays.
    #[test]
    fn a_click_that_hides_the_sidebar_leaves_the_button_marked_under_the_pointer() {
        let mut state = flux();
        assert!(click(&mut state, ON_THE_BUTTON));
        assert_eq!(sidebar_drawn(&state), None);
        assert_eq!(washes(&state), [WASH]);
        assert!(state.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
        assert_eq!(washes(&state), []);
    }

    #[test]
    fn a_click_after_the_pointer_left_the_window_changes_nothing() {
        let mut state = flux();
        assert!(state.given(Input::PointerMoved(ON_THE_BUTTON)));
        assert!(state.given(Input::PointerLeft));
        let pressed = state.given(Input::Button {
            button: Button::Left,
            press: Press::Pressed,
        });
        assert!(!pressed);
        assert!(sidebar_drawn(&state).is_some());
    }

    #[test]
    fn a_remapped_key_runs_the_action_and_the_old_one_does_not() {
        let default = chord_of(Action::ToggleSidebar);
        let e = Chord::new(default.modifiers, KeySpec::Char('e'));
        let remapped = Keymap::new(&[(Action::ToggleSidebar, e)]);
        let mut state = State::new(
            WINDOW,
            remapped,
            Some(PathBuf::from(HOME)),
            theme(),
            Config::default().sidebar,
        );
        assert!(!press(&mut state, default));
        assert!(sidebar_drawn(&state).is_some());
        assert!(press(&mut state, e));
        assert_eq!(sidebar_drawn(&state), None);
    }

    #[test]
    fn a_new_scale_redraws_and_the_layout_in_points_stays() {
        let mut state = flux();
        assert!(state.given(Input::Scale(Scale(2.0))));
        assert_eq!(
            sidebar_drawn(&state),
            Some(Rect::new(0.0, 34.0, 230.0, 566.0))
        );
    }

    #[test]
    fn flux_opens_not_quitting() {
        assert!(!flux().quitting());
    }

    #[test]
    fn the_close_pane_chord_closes_the_last_pane_and_quits() {
        let mut state = flux();
        assert!(press(&mut state, chord_of(Action::ClosePane)));
        assert!(state.quitting());
    }

    #[test]
    fn w_alone_is_typing_and_does_not_quit() {
        let mut state = flux();
        assert!(!press(
            &mut state,
            Chord::new(Modifiers::default(), KeySpec::Char('w'))
        ));
        assert!(!state.quitting());
    }

    #[test]
    fn the_close_button_quits_while_nothing_runs() {
        let mut state = flux();
        assert!(!state.given(Input::QuitRequested));
        assert!(state.quitting());
    }

    #[test]
    fn the_window_coming_on_screen_redraws_it() {
        let mut state = flux();
        assert!(state.given(Input::Shown));
        assert!(!state.given(Input::Hidden));
    }

    #[test]
    fn a_resize_lays_out_again() {
        let theme = theme();
        let mut state = flux();
        state.resize(Size::new(500.0, 300.0));
        assert_eq!(
            sidebar_drawn(&state),
            Some(Rect::new(0.0, 34.0, 230.0, 266.0))
        );
        // The default theme's title bar is its background's color.
        assert_eq!(theme.ui.titlebar_bg, theme.background);
        let title_bar_and_main: Vec<Rect> = state
            .drawn()
            .rects()
            .filter(|&(_, color)| color == theme.background)
            .map(|(rect, _)| rect)
            .collect();
        assert_eq!(
            title_bar_and_main,
            [
                Rect::new(0.0, 0.0, 500.0, 34.0),
                Rect::new(230.0, 34.0, 270.0, 266.0)
            ]
        );
    }

    #[test]
    fn the_theme_colors_are_the_ones_drawn() {
        let theme = theme();
        let list = flux().drawn();
        let colors: Vec<Color> = list.rects().map(|(_, color)| color).collect();
        assert!(colors.contains(&theme.ui.titlebar_bg));
        assert!(colors.contains(&theme.ui.divider));
        assert!(colors.contains(&theme.ui.tab_bg));
        assert!(colors.contains(&theme.background));
        assert!(colors.contains(&theme.ui.tab_focused_bg));
        let icons: Vec<Color> = list.icons().map(|(_, _, color)| color).collect();
        assert_eq!(icons, [theme.ui.tab_text]);
        let texts: Vec<Color> = list.texts().map(|text| text.color).collect();
        assert_eq!(texts, [theme.ui.tab_focused_text]);
    }

    #[test]
    fn the_first_tab_starts_at_home_and_is_called_by_it() {
        let list = flux().drawn();
        let titles: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
        assert_eq!(titles, ["~"]);
    }

    #[test]
    fn with_the_sidebar_hidden_no_title_is_drawn() {
        let mut state = flux();
        state.run(Action::ToggleSidebar);
        assert_eq!(state.drawn().texts().count(), 0);
    }
}
