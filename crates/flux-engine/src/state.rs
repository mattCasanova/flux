use std::fmt;
use std::path::PathBuf;
use std::time::Instant;

use flux_config::Sidebar as SidebarSettings;
use flux_drawlist::DrawList;
use flux_font::Measure;
use flux_input::{Button, Input, KeyInput, Modifiers, PointerShape, Press};
use flux_keys::{Action, Keymap};
use flux_math::{Point, Rect, Size};
use flux_mux::{Axis, Mux, Step, Toward};
use flux_notices::{Notice, Notices};
use flux_theme::Theme;
use flux_views::{Context, Hit, MainArea, Root, Sidebar, SidebarHit, View};

use crate::menu_link::MenuLink;

// What the views need of the window: its size, and how much of its
// top left the system's own buttons cover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WindowShape {
    pub(crate) size: Size,
    pub(crate) buttons_width: f32,
}

// Everything Flux knows, with no window and no GPU, so a test drives
// it the way the window does: inputs in, a draw list out. It routes
// and holds no rules of its own: an input goes to the part it belongs
// to (the mux, the sidebar), which keeps its own state to itself.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct State {
    window: WindowShape,
    pointer: Option<Point>,
    modifiers: Modifiers,
    keymap: Keymap,
    home: Option<PathBuf>,
    mux: Mux,
    theme: Theme,
    sidebar: Sidebar,
    main_area: MainArea,
    notices: Notices,
    menu: MenuLink,
    quitting: bool,
}

impl State {
    // The first pane starts at home, as the old Flux's shell did.
    pub(crate) fn new(
        window: WindowShape,
        keymap: Keymap,
        home: Option<PathBuf>,
        theme: Theme,
        sidebar: SidebarSettings,
    ) -> Self {
        Self {
            window,
            pointer: None,
            modifiers: Modifiers::default(),
            keymap,
            mux: Mux::new(home.clone()),
            home,
            theme,
            sidebar: Sidebar::new(sidebar.shown, sidebar.width),
            main_area: MainArea::new(),
            notices: Notices::new(),
            menu: MenuLink::new(),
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
    // `now` is the moment of the input: the state never asks the time.
    #[must_use]
    pub(crate) fn input(&mut self, input: Input, text: &dyn Measure, now: Instant) -> bool {
        match input {
            Input::Key(key) => self.key(&key, now),
            Input::Modifiers(modifiers) => {
                self.modifiers = modifiers;
                false
            }
            Input::PointerMoved(point) => self.point(Some(point), text),
            Input::PointerLeft => self.point(None, text),
            Input::Button {
                button: Button::Left,
                press: Press::Pressed,
            } => self.press(text, now),
            // What was held is let go, and what is under the pointer
            // is marked again. The window losing the keyboard lets go
            // too: the button's release may go to another window.
            Input::Button {
                button: Button::Left,
                press: Press::Released,
            }
            | Input::FocusLost => {
                let edge = self.sidebar.let_go();
                let gap = self.main_area.let_go();
                edge || gap
            }
            // A new scale: the layout is in points and stays, and the
            // renderer draws it again at the new size. Shown: macOS gives
            // no frame to draw into until the window is on screen, so the
            // first frames at launch are lost, and it is drawn again.
            Input::Scale(_) | Input::Shown => true,
            Input::QuitRequested => {
                self.quit();
                false
            }
            Input::Button { .. } | Input::Wheel(_) | Input::FocusGained | Input::Hidden => false,
        }
    }

    // A chord's action comes first, whatever has the keys: only a key
    // the keymap gives no action is typing.
    fn key(&mut self, key: &KeyInput, now: Instant) -> bool {
        if let Some(action) = self.keymap.action_for(key, self.modifiers) {
            return self.menu.key_may_run(action, now) && {
                self.run(action, now);
                true
            };
        }
        self.sidebar.key(key, self.modifiers)
    }

    // A line picked in the menu bar, by the mouse or by its key. It
    // does what its key does. True when what is drawn has changed.
    #[must_use]
    pub(crate) fn pick(&mut self, action: Action, now: Instant) -> bool {
        self.menu.menu_may_run(action, now) && {
            self.run(action, now);
            true
        }
    }

    // Every way to do something that has a name ends here: a key, a
    // button, a line of the menu bar, and later the command palette.
    pub(crate) fn run(&mut self, action: Action, now: Instant) {
        log::debug!("action: {action:?}");
        match action {
            Action::ToggleSidebar => self.sidebar.toggle(),
            Action::Quit => self.quit(),
            Action::NewTab => {
                if let Err(full) = self.mux.new_tab() {
                    self.refuse("no new tab", &full, now);
                }
            }
            Action::NextTab => {
                self.mux.cycle_tab(Step::Next);
            }
            Action::PrevTab => {
                self.mux.cycle_tab(Step::Previous);
            }
            Action::SplitRight => self.split(Axis::Across, now),
            Action::SplitDown => self.split(Axis::Down, now),
            Action::FocusPaneLeft => self.focus_toward(Toward::Left),
            Action::FocusPaneRight => self.focus_toward(Toward::Right),
            Action::FocusPaneUp => self.focus_toward(Toward::Up),
            Action::FocusPaneDown => self.focus_toward(Toward::Down),
            // The last pane of the last tab: none is left.
            Action::ClosePane => {
                if self.mux.close_pane() {
                    self.quit();
                }
            }
            Action::CloseTab => {
                if self.mux.close_tab(self.mux.current()) {
                    self.quit();
                }
            }
        }
    }

    fn split(&mut self, axis: Axis, now: Instant) {
        if let Err(refused) = MainArea::split(axis, self.panes_room(), &mut self.mux) {
            self.refuse("no split", &refused, now);
        }
    }

    // A thing asked for and not done is said on screen, in the words
    // of whatever refused it, and in the log, where `what` says what
    // was not done.
    fn refuse(&mut self, what: &str, why: &dyn fmt::Display, now: Instant) {
        log::warn!("{what}: {why}");
        self.notices.say(Notice::warning(why.to_string()), now);
    }

    // What the clock alone has changed since the last look: a notice
    // whose time is up comes down. True when what is drawn changed.
    pub(crate) fn tick(&mut self, now: Instant) -> bool {
        self.notices.expire(now)
    }

    // The next moment the clock alone will change what is drawn.
    pub(crate) fn next_wake(&self, now: Instant) -> Option<Instant> {
        self.notices.deadline(now)
    }

    fn focus_toward(&mut self, toward: Toward) {
        self.mux.focus_toward(toward, self.panes_room());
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

    pub(crate) fn draw_list(&self, text: &dyn Measure, now: Instant) -> DrawList {
        let mut list = DrawList::new();
        let context = Context {
            notice: self.notices.current(now),
            ..self.context(text)
        };
        self.root().draw(self.bounds(), context, &mut list);
        list
    }

    // A left press: the views say what is under the pointer, and the
    // part it belongs to says what a press there does. A press off
    // the sidebar takes the keys from its search field.
    fn press(&mut self, text: &dyn Measure, now: Instant) -> bool {
        match self.under_the_pointer(text) {
            Some(Hit::Button(action)) => {
                self.sidebar.leave_search();
                self.run(action, now);
                true
            }
            Some(Hit::Sidebar(hit)) => self.sidebar.press(hit, &mut self.mux),
            Some(Hit::Pane(pane)) => {
                let left_search = self.sidebar.leave_search();
                self.mux.focus_pane(pane) || left_search
            }
            Some(Hit::Gap(gap)) => {
                self.main_area.take_hold(gap);
                self.sidebar.leave_search()
            }
            None => self.sidebar.leave_search(),
        }
    }

    // What is under the pointer is what the views mark there, so the
    // pointer coming onto a thing that shows it, or off one, is all
    // that redraws.
    // While a part holds the pointer, a move is that part's and
    // nothing is asked what is under it.
    fn point(&mut self, pointer: Option<Point>, text: &dyn Measure) -> bool {
        let Some(held) = self.held() else {
            let before = self.shown_under_the_pointer(text);
            self.pointer = pointer;
            return self.shown_under_the_pointer(text) != before;
        };
        self.pointer = pointer;
        let Some(at) = pointer else {
            return false;
        };
        match held {
            // The sidebar's left is the window's.
            Held::SidebarEdge => self.sidebar.drag(at.x),
            // A gap whose pane closed is let go by this move, which
            // may bring the pointer, free again, onto a thing that
            // shows it. While the gap is held nothing is under it.
            Held::Gap(_) => {
                let room = self.panes_room();
                let moved = self.main_area.drag(at, room, &mut self.mux);
                moved || self.shown_under_the_pointer(text).is_some()
            }
        }
    }

    // What under the pointer is drawn differently for its being
    // there: a move onto, or off, anything else redraws nothing.
    fn shown_under_the_pointer(&self, text: &dyn Measure) -> Option<Hit> {
        self.under_the_pointer(text)
            .filter(|hit| hit.shows_the_pointer())
    }

    // Nothing, while a part holds the pointer: no row is marked and
    // no tooltip shown under a pointer that is dragging.
    fn under_the_pointer(&self, text: &dyn Measure) -> Option<Hit> {
        let at = self.free_pointer()?;
        self.root().hit(self.bounds(), self.context(text), at)
    }

    const fn free_pointer(&self) -> Option<Point> {
        if self.held().is_some() {
            None
        } else {
            self.pointer
        }
    }

    // Each part keeps its own hold; this is the one place that asks
    // them all, so a new thing to hold is a new arm wherever a hold
    // matters.
    const fn held(&self) -> Option<Held> {
        if self.sidebar.holds_pointer() {
            return Some(Held::SidebarEdge);
        }
        match self.main_area.held_axis() {
            Some(axis) => Some(Held::Gap(axis)),
            None => None,
        }
    }

    // None while its edge is held: a width on its way to another is
    // not yet one to keep.
    pub(crate) const fn sidebar_width_at_rest(&self) -> Option<f32> {
        if self.sidebar.holds_pointer() {
            None
        } else {
            Some(self.sidebar.width())
        }
    }

    // The old Flux's: the resize arrows over the sidebar's edge or a
    // gap between panes, and for as long as one is held, wherever the
    // pointer goes.
    pub(crate) fn pointer_shape(&self, text: &dyn Measure) -> PointerShape {
        match self.held() {
            Some(Held::SidebarEdge) => PointerShape::SplitAcross,
            Some(Held::Gap(axis)) => arrows_along(axis),
            None => match self.under_the_pointer(text) {
                Some(Hit::Sidebar(SidebarHit::Edge)) => PointerShape::SplitAcross,
                Some(Hit::Gap(gap)) => arrows_along(gap.axis()),
                Some(
                    Hit::Button(_)
                    | Hit::Pane(_)
                    | Hit::Sidebar(SidebarHit::Row(_) | SidebarHit::Search),
                )
                | None => PointerShape::Arrow,
            },
        }
    }

    // Built for one draw or one hit: it holds nothing of its own.
    const fn root(&self) -> Root<'_> {
        Root {
            sidebar: &self.sidebar,
            main_area: &self.main_area,
            window_buttons_width: self.window.buttons_width,
        }
    }

    fn context<'a>(&'a self, text: &'a dyn Measure) -> Context<'a> {
        Context {
            theme: &self.theme,
            pointer: self.free_pointer(),
            keymap: &self.keymap,
            text,
            tabs: &self.mux,
            home: self.home.as_deref(),
            // Only a draw shows it, and a draw knows the moment.
            notice: None,
        }
    }

    const fn bounds(&self) -> Rect {
        Rect {
            origin: Point::new(0.0, 0.0),
            size: self.window.size,
        }
    }

    // Where the panes lie on screen, which is the views' to say.
    fn panes_room(&self) -> Rect {
        self.root().panes_room(self.bounds())
    }
}

// What holds the pointer: every move is its own until it lets go.
#[derive(Clone, Copy)]
enum Held {
    SidebarEdge,
    Gap(Axis),
}

// The gap of a split across moves left and right, and of one down, up
// and down.
const fn arrows_along(axis: Axis) -> PointerShape {
    match axis {
        Axis::Across => PointerShape::SplitAcross,
        Axis::Down => PointerShape::SplitDown,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use flux_color::Color;
    use flux_config::{Config, Sidebar};
    use flux_drawlist::DrawList;
    use flux_input::{Button, Input, Key, KeyInput, Modifiers, NamedKey, PointerShape, Press};
    use flux_keys::{Action, Chord, KeySpec, Keymap};
    use flux_math::{Point, Rect, Scale, Size};
    use flux_mux::{Tab, TabId};
    use flux_notices::SHOWN_FOR;
    use flux_testlog::{at, logged};
    use flux_theme::{DEFAULT_THEME, Theme, Themes};
    use log::Level;

    use super::{State, WindowShape};
    use crate::constants::SAME_PRESS;
    use crate::fakes::HalfItsSize;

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

    impl State {
        // Where a test does not turn on the time, any moment does.
        fn given(&mut self, input: Input) -> bool {
            self.input(input, &HalfItsSize, Instant::now())
        }

        fn drawn(&self) -> DrawList {
            self.draw_list(&HalfItsSize, Instant::now())
        }

        fn act(&mut self, action: Action) {
            self.run(action, Instant::now());
        }

        fn shape(&self) -> PointerShape {
            self.pointer_shape(&HalfItsSize)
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

    fn key_of(chord: Chord) -> Input {
        let key = match chord.key {
            KeySpec::Char(letter) => Key::Character(letter.to_string()),
            KeySpec::Named(named) => Key::Named(named),
        };
        Input::Key(KeyInput {
            logical: key.clone(),
            unmodified: key,
            text: None,
            press: Press::Pressed,
            repeat: false,
        })
    }

    fn press(state: &mut State, chord: Chord) -> bool {
        assert!(
            !state.given(Input::Modifiers(chord.modifiers)),
            "a modifier alone draws nothing"
        );
        state.given(key_of(chord))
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
        state.act(Action::ToggleSidebar);
        assert_eq!(
            sidebar_drawn(&state),
            Some(Rect::new(0.0, 34.0, 269.0, 566.0))
        );
    }

    #[test]
    fn running_toggle_sidebar_hides_it_then_shows_it() {
        let mut state = flux();
        state.act(Action::ToggleSidebar);
        assert_eq!(sidebar_drawn(&state), None);
        state.act(Action::ToggleSidebar);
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
        state.act(Action::ToggleSidebar);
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
        let title_bar_head_and_main: Vec<Rect> = state
            .drawn()
            .rects()
            .filter(|&(_, color)| color == theme.background)
            .map(|(rect, _)| rect)
            .collect();
        assert_eq!(
            title_bar_head_and_main,
            [
                Rect::new(0.0, 0.0, 500.0, 34.0),
                Rect::new(0.0, 34.0, 230.0, 34.0),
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
        assert_eq!(
            icons,
            [theme.ui.tab_text, theme.ui.tab_text, theme.ui.input_dim],
            "the two buttons and the search field's"
        );
        let texts: Vec<Color> = list.texts().map(|text| text.color).collect();
        assert_eq!(texts, [theme.ui.input_dim, theme.ui.tab_focused_text]);
    }

    #[test]
    fn the_first_tab_starts_at_home_and_is_called_by_it() {
        let list = flux().drawn();
        let titles: Vec<&str> = list.texts().map(|text| text.content.as_str()).collect();
        assert_eq!(titles, [PLACEHOLDER, "~"]);
    }

    #[test]
    fn with_the_sidebar_hidden_no_title_is_drawn() {
        let mut state = flux();
        state.act(Action::ToggleSidebar);
        assert_eq!(state.drawn().texts().count(), 0);
    }

    const PLACEHOLDER: &str = "Search tabs...";
    // Top to bottom, where the sidebar's head is: its search field's
    // words are there, and no row's.
    const HEAD: std::ops::Range<f32> = 34.0..68.0;

    // Each row's top, in the sidebar's order, and whether it is the
    // one marked as in front.
    fn rows(state: &State) -> Vec<(f32, bool)> {
        let ui = theme().ui;
        let marked: Vec<Rect> = state
            .drawn()
            .rects()
            .filter(|&(_, color)| color == ui.tab_focused_bg)
            .map(|(rect, _)| rect)
            .collect();
        state
            .drawn()
            .texts()
            .filter(|text| !HEAD.contains(&text.origin.y))
            .map(|text| {
                let in_front = text.color == ui.tab_focused_text;
                let on_the_mark = marked
                    .iter()
                    .any(|row| row.origin.y < text.origin.y && text.origin.y < row.bottom());
                assert_eq!(in_front, on_the_mark, "the mark and the color agree");
                (text.origin.y, in_front)
            })
            .collect()
    }

    fn in_front(state: &State) -> Vec<bool> {
        rows(state).into_iter().map(|(_, front)| front).collect()
    }

    // Every tab is called `~`, so only its id says which is which.
    fn ids(state: &State) -> Vec<TabId> {
        state.mux.tabs().iter().map(Tab::id).collect()
    }

    fn with_tabs(count: usize) -> State {
        let mut state = flux();
        for _ in 1..count {
            state.act(Action::NewTab);
        }
        state
    }

    #[test]
    fn the_new_tab_chord_adds_a_row_under_the_last_and_brings_it_in_front() {
        let mut state = flux();
        assert_eq!(in_front(&state), [true]);
        assert!(press(&mut state, chord_of(Action::NewTab)));
        assert_eq!(in_front(&state), [false, true]);
        let tops: Vec<f32> = rows(&state).into_iter().map(|(top, _)| top).collect();
        assert!(tops[0] < tops[1], "{tops:?}");
        assert_eq!(
            said(&state),
            [PLACEHOLDER, "~", "~"],
            "it starts where the first is"
        );
    }

    #[test]
    fn next_and_previous_tab_go_round_the_rows() {
        let mut state = with_tabs(3);
        state.act(Action::NextTab);
        assert_eq!(in_front(&state), [true, false, false]);
        state.act(Action::PrevTab);
        assert_eq!(in_front(&state), [false, false, true]);
        state.act(Action::PrevTab);
        assert_eq!(in_front(&state), [false, true, false]);
    }

    #[test]
    fn the_close_tab_chord_closes_the_tab_in_front_and_flux_stays_open() {
        let mut state = with_tabs(3);
        state.act(Action::PrevTab);
        let before = ids(&state);
        assert!(press(&mut state, chord_of(Action::CloseTab)));
        assert_eq!(ids(&state), [before[0], before[2]], "the middle one");
        assert_eq!(in_front(&state), [false, true]);
        assert!(!state.quitting());
    }

    #[test]
    fn closing_the_pane_of_a_tab_closes_the_tab_while_others_are_open() {
        let mut state = with_tabs(2);
        let before = ids(&state);
        state.act(Action::ClosePane);
        assert_eq!(ids(&state), [before[0]], "the one in front went");
        assert_eq!(in_front(&state), [true]);
        assert!(!state.quitting());
    }

    #[test]
    fn closing_the_last_tab_quits() {
        let mut state = with_tabs(2);
        state.act(Action::CloseTab);
        assert!(!state.quitting());
        state.act(Action::CloseTab);
        assert!(state.quitting());
        assert_eq!(rows(&state), [], "no row is left to draw");
    }

    const ON_THE_PLUS: Point = Point::new(209.0, 51.0);
    const ON_THE_SEARCH: Point = Point::new(100.0, 51.0);
    const ON_THE_FIRST_ROW: Point = Point::new(100.0, 80.0);
    const ON_THE_SECOND_ROW: Point = Point::new(100.0, 110.0);

    fn hovered(state: &State) -> Vec<Rect> {
        let ui = theme().ui;
        let faint = ui.tab_bg.between(ui.tab_focused_bg);
        state
            .drawn()
            .rects()
            .filter(|&(_, color)| color == faint)
            .map(|(rect, _)| rect)
            .collect()
    }

    #[test]
    fn a_press_on_a_row_brings_its_tab_in_front() {
        let mut state = with_tabs(3);
        let before = ids(&state);
        assert!(click(&mut state, ON_THE_FIRST_ROW));
        assert_eq!(in_front(&state), [true, false, false]);
        assert_eq!(ids(&state), before, "no tab opened, closed or moved");
    }

    #[test]
    fn a_press_on_the_row_in_front_draws_nothing_new() {
        let mut state = with_tabs(2);
        assert!(
            state.given(Input::PointerMoved(ON_THE_SECOND_ROW)),
            "the pointer came onto a row"
        );
        assert_eq!(hovered(&state), [], "the row in front has its own mark");
        assert!(!state.given(LEFT_PRESS));
        assert_eq!(in_front(&state), [false, true]);
    }

    #[test]
    fn a_press_on_the_plus_opens_a_tab() {
        let mut state = flux();
        assert!(click(&mut state, ON_THE_PLUS));
        assert!(state.given(Input::PointerLeft), "its tooltip goes");
        assert_eq!(in_front(&state), [false, true]);
    }

    #[test]
    fn the_pointer_on_a_row_marks_it_and_the_next_row_takes_the_mark() {
        let mut state = with_tabs(3);
        assert_eq!(hovered(&state), []);
        assert!(state.given(Input::PointerMoved(ON_THE_FIRST_ROW)));
        assert_eq!(hovered(&state), [Rect::new(6.0, 74.0, 218.0, 32.0)]);
        let along_it = Point::new(150.0, 90.0);
        assert!(!state.given(Input::PointerMoved(along_it)), "the same row");
        assert!(state.given(Input::PointerMoved(ON_THE_SECOND_ROW)));
        assert_eq!(hovered(&state), [Rect::new(6.0, 107.0, 218.0, 32.0)]);
        assert!(state.given(Input::PointerLeft));
        assert_eq!(hovered(&state), []);
    }

    const LEFT_PRESS: Input = Input::Button {
        button: Button::Left,
        press: Press::Pressed,
    };

    // Nothing is kept of what the pointer was on: the hit is worked
    // out from the rows as they are now, so neither a mark nor a press
    // can land on a row that has gone.
    #[test]
    fn a_row_that_closes_under_a_still_pointer_leaves_nothing_there_to_press() {
        let mut state = with_tabs(2);
        assert!(state.given(Input::PointerMoved(ON_THE_SECOND_ROW)));
        state.act(Action::CloseTab);
        assert_eq!(in_front(&state), [true], "one row, above the pointer");
        assert_eq!(hovered(&state), []);
        assert!(!state.given(LEFT_PRESS), "no row is under it now");
        assert_eq!(in_front(&state), [true]);
    }

    // The tab that was under the pointer slides up from under it. The
    // mark, and a press, belong to the row that is there now.
    #[test]
    fn rows_that_slide_under_a_still_pointer_leave_the_mark_on_the_row_now_there() {
        let mut state = with_tabs(3);
        state.act(Action::NextTab);
        assert_eq!(in_front(&state), [true, false, false]);
        let before = ids(&state);
        let second_row = Rect::new(6.0, 107.0, 218.0, 32.0);
        assert!(state.given(Input::PointerMoved(ON_THE_SECOND_ROW)));
        assert_eq!(hovered(&state), [second_row]);
        state.act(Action::CloseTab);
        assert_eq!(ids(&state), [before[1], before[2]]);
        assert_eq!(in_front(&state), [true, false], "the second slid up");
        assert_eq!(hovered(&state), [second_row], "on what was the third");
        assert!(state.given(LEFT_PRESS));
        assert_eq!(in_front(&state), [false, true]);
        assert_eq!(state.mux.current_tab().map(Tab::id), Some(before[2]));
    }

    #[test]
    fn the_pointer_on_the_plus_shows_new_tab_and_its_keys() {
        let mut state = flux();
        assert!(state.given(Input::PointerMoved(ON_THE_PLUS)));
        let keys = chord_of(Action::NewTab).to_symbols();
        assert_eq!(said(&state), [PLACEHOLDER, "~", "New tab", &keys]);
    }

    fn type_key(state: &mut State, text: &str) -> bool {
        state.given(Input::Key(KeyInput {
            logical: Key::Character(text.to_owned()),
            unmodified: Key::Character(text.to_lowercase()),
            text: Some(text.to_owned()),
            press: Press::Pressed,
            repeat: false,
        }))
    }

    fn press_named(state: &mut State, key: NamedKey) -> bool {
        state.given(Input::Key(KeyInput {
            logical: Key::Named(key),
            unmodified: Key::Named(key),
            text: None,
            press: Press::Pressed,
            repeat: false,
        }))
    }

    // The search field's caret, told by its color: nothing else is
    // drawn as a rect in the cursor's.
    fn caret(state: &State) -> Option<Rect> {
        state
            .drawn()
            .rects()
            .find(|&(_, color)| color == state.theme.cursor)
            .map(|(rect, _)| rect)
    }

    fn searched(state: &State) -> &str {
        state.sidebar.search().text()
    }

    fn searching() -> State {
        let mut state = flux();
        assert!(click(&mut state, ON_THE_SEARCH), "the caret comes");
        state
    }

    #[test]
    fn typing_goes_nowhere_until_the_search_field_is_pressed() {
        let mut state = flux();
        assert_eq!(caret(&state), None);
        assert!(!type_key(&mut state, "a"));
        assert_eq!(searched(&state), "");
        assert_eq!(said(&state), [PLACEHOLDER, "~"]);
    }

    #[test]
    fn a_press_on_the_search_field_puts_the_caret_in_it_before_its_placeholder() {
        let state = searching();
        assert_eq!(caret(&state), Some(Rect::new(29.0, 43.0, 1.5, 16.0)));
        assert_eq!(said(&state), [PLACEHOLDER, "~"]);
    }

    #[test]
    fn a_second_press_on_the_search_field_draws_nothing_new() {
        let mut state = searching();
        assert!(!state.given(LEFT_PRESS));
        assert!(caret(&state).is_some());
    }

    #[test]
    fn what_is_typed_takes_the_placeholder_s_place_and_the_caret_follows_it() {
        let mut state = searching();
        assert!(type_key(&mut state, "f"));
        assert!(type_key(&mut state, "l"));
        assert_eq!(said(&state), ["fl", "~"]);
        assert_eq!(caret(&state).map(|caret| caret.origin.x), Some(42.0));
        assert!(press_named(&mut state, NamedKey::Backspace));
        assert_eq!(said(&state), ["f", "~"]);
        assert!(press_named(&mut state, NamedKey::Backspace));
        assert_eq!(said(&state), [PLACEHOLDER, "~"]);
        assert!(!press_named(&mut state, NamedKey::Backspace), "none left");
    }

    #[test]
    fn a_capital_typed_with_shift_held_goes_in_as_a_capital() {
        let mut state = searching();
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        assert!(!state.given(Input::Modifiers(shift)));
        assert!(type_key(&mut state, "F"));
        assert_eq!(searched(&state), "F");
    }

    #[test]
    fn what_is_typed_leaves_no_row_out_yet() {
        let mut state = with_tabs(3);
        assert!(click(&mut state, ON_THE_SEARCH));
        assert!(type_key(&mut state, "zzz"));
        assert_eq!(in_front(&state), [false, false, true]);
    }

    #[test]
    fn a_chord_runs_its_action_while_searching_and_types_nothing() {
        let mut state = searching();
        assert!(type_key(&mut state, "a"));
        assert!(press(&mut state, chord_of(Action::NewTab)));
        assert_eq!(in_front(&state), [false, true], "a tab opened");
        assert_eq!(searched(&state), "a", "the chord's letter was not typed");
        assert!(
            caret(&state).is_some(),
            "and the keys are still the field's"
        );
        assert!(!state.given(Input::Modifiers(Modifiers::default())));
        assert!(type_key(&mut state, "b"));
        assert_eq!(searched(&state), "ab");
    }

    #[test]
    fn escape_takes_the_caret_away_and_keeps_what_was_typed() {
        let mut state = searching();
        assert!(type_key(&mut state, "a"));
        assert!(press_named(&mut state, NamedKey::Escape));
        assert_eq!(caret(&state), None);
        assert_eq!(said(&state), ["a", "~"]);
        assert!(!type_key(&mut state, "b"), "typing goes nowhere again");
        assert_eq!(searched(&state), "a");
        assert!(
            !press_named(&mut state, NamedKey::Escape),
            "nothing to leave"
        );
        assert!(!state.quitting());
    }

    #[test]
    fn a_press_anywhere_else_takes_the_caret_away() {
        for elsewhere in [IN_THE_MAIN_AREA, ON_THE_WINDOWS_BUTTONS, ON_THE_FIRST_ROW] {
            let mut state = searching();
            assert!(click(&mut state, elsewhere), "{elsewhere:?}");
            assert_eq!(caret(&state), None, "{elsewhere:?}");
            assert!(!type_key(&mut state, "a"));
            assert_eq!(searched(&state), "");
        }
    }

    #[test]
    fn a_press_on_the_plus_takes_the_caret_away_and_opens_its_tab() {
        let mut state = searching();
        assert!(click(&mut state, ON_THE_PLUS));
        assert_eq!(caret(&state), None);
        assert_eq!(ids(&state).len(), 2);
    }

    #[test]
    fn hiding_the_sidebar_takes_the_keys_from_its_search_field() {
        let mut state = searching();
        state.act(Action::ToggleSidebar);
        assert!(!type_key(&mut state, "a"), "into a field no one can see");
        state.act(Action::ToggleSidebar);
        assert_eq!(searched(&state), "");
        assert_eq!(caret(&state), None, "shown again, it waits for a press");
    }

    #[test]
    fn the_pointer_coming_onto_the_search_field_or_off_it_draws_nothing_new() {
        let mut state = flux();
        assert!(!state.given(Input::PointerMoved(ON_THE_SEARCH)));
        let along_it = Point::new(60.0, 45.0);
        assert!(!state.given(Input::PointerMoved(along_it)));
        assert!(!state.given(Input::PointerMoved(IN_THE_MAIN_AREA)));
        assert!(!state.given(Input::PointerMoved(ON_THE_SEARCH)));
        assert!(state.given(Input::PointerMoved(ON_THE_FIRST_ROW)), "a row");
        assert!(state.given(Input::PointerMoved(ON_THE_SEARCH)), "off it");
    }

    const ON_THE_EDGE: Point = Point::new(231.0, 300.0);
    const LEFT_RELEASE: Input = Input::Button {
        button: Button::Left,
        press: Press::Released,
    };

    // Where a test does not ask whether the move drew anything.
    fn point_at(state: &mut State, at: Point) {
        let _redrawn = state.given(Input::PointerMoved(at));
    }

    // With the sidebar's edge held, after a press on it.
    fn holding_the_edge() -> State {
        let mut state = flux();
        assert!(
            !click(&mut state, ON_THE_EDGE),
            "a press alone draws nothing"
        );
        state
    }

    fn sidebar_width(state: &State) -> Option<f32> {
        sidebar_drawn(state).map(|sidebar| sidebar.size.width)
    }

    #[test]
    fn the_pointer_is_the_resize_arrows_over_the_sidebars_edge_and_an_arrow_elsewhere() {
        let mut state = flux();
        assert_eq!(state.shape(), PointerShape::Arrow);
        assert!(
            !state.given(Input::PointerMoved(ON_THE_EDGE)),
            "the shape is the window's to show: nothing is drawn"
        );
        assert_eq!(state.shape(), PointerShape::SplitAcross);
        for elsewhere in [IN_THE_MAIN_AREA, ON_THE_FIRST_ROW, ON_THE_BUTTON] {
            point_at(&mut state, elsewhere);
            assert_eq!(state.shape(), PointerShape::Arrow, "{elsewhere:?}");
        }
        point_at(&mut state, ON_THE_EDGE);
        assert!(!state.given(Input::PointerLeft));
        assert_eq!(state.shape(), PointerShape::Arrow, "off the window");
    }

    #[test]
    fn a_hidden_sidebar_has_no_edge_to_take_hold_of() {
        let mut state = hidden();
        assert!(!click(&mut state, ON_THE_EDGE));
        assert_eq!(state.shape(), PointerShape::Arrow);
        assert!(!state.given(Input::PointerMoved(Point::new(400.0, 300.0))));
        state.act(Action::ToggleSidebar);
        assert_eq!(sidebar_width(&state), Some(230.0));
    }

    #[test]
    fn dragging_the_edge_makes_the_sidebar_as_wide_as_where_the_pointer_is() {
        let mut state = holding_the_edge();
        assert_eq!(
            sidebar_width(&state),
            Some(230.0),
            "a press alone moves nothing"
        );
        assert!(state.given(Input::PointerMoved(Point::new(300.4, 310.0))));
        assert_eq!(sidebar_width(&state), Some(300.0));
        let theme = theme();
        let main = state
            .drawn()
            .rects()
            .filter(|&(_, color)| color == theme.background)
            .map(|(rect, _)| rect)
            .last();
        assert_eq!(main, Some(Rect::new(300.0, 34.0, 700.0, 566.0)));
        assert!(
            !state.given(Input::PointerMoved(Point::new(299.8, 400.0))),
            "the same whole point draws nothing new"
        );
        assert!(state.given(Input::PointerMoved(Point::new(150.0, 300.0))));
        assert_eq!(sidebar_width(&state), Some(150.0));
    }

    // What the engine saves: never a width the drag is still passing.
    #[test]
    fn the_sidebars_width_is_at_rest_only_while_its_edge_is_not_held() {
        let mut state = flux();
        assert_eq!(state.sidebar_width_at_rest(), Some(230.0));
        assert!(!click(&mut state, ON_THE_EDGE));
        assert_eq!(state.sidebar_width_at_rest(), None);
        assert!(state.given(Input::PointerMoved(Point::new(300.0, 300.0))));
        assert_eq!(state.sidebar_width_at_rest(), None);
        assert!(state.given(LEFT_RELEASE));
        assert_eq!(state.sidebar_width_at_rest(), Some(300.0));
    }

    #[test]
    fn a_drag_ended_by_hiding_the_sidebar_or_losing_the_keyboard_leaves_its_width_at_rest() {
        let mut hidden = holding_the_edge();
        assert!(hidden.given(Input::PointerMoved(Point::new(300.0, 300.0))));
        hidden.act(Action::ToggleSidebar);
        assert_eq!(hidden.sidebar_width_at_rest(), Some(300.0));
        let mut unfocused = holding_the_edge();
        assert!(unfocused.given(Input::PointerMoved(Point::new(180.0, 300.0))));
        assert!(unfocused.given(Input::FocusLost));
        assert_eq!(unfocused.sidebar_width_at_rest(), Some(180.0));
    }

    #[test]
    fn a_drag_stops_at_the_narrowest_and_the_widest_a_drag_makes_it() {
        let mut state = holding_the_edge();
        assert!(state.given(Input::PointerMoved(Point::new(5.0, 300.0))));
        assert_eq!(sidebar_width(&state), Some(120.0));
        assert!(state.given(Input::PointerMoved(Point::new(900.0, 300.0))));
        assert_eq!(sidebar_width(&state), Some(480.0));
    }

    #[test]
    fn letting_go_of_the_edge_leaves_the_sidebar_as_wide_as_it_was_dragged() {
        let mut state = holding_the_edge();
        assert!(state.given(Input::PointerMoved(Point::new(300.0, 300.0))));
        assert!(
            state.given(LEFT_RELEASE),
            "what is under the pointer shows again"
        );
        assert_eq!(
            state.shape(),
            PointerShape::SplitAcross,
            "still on the edge"
        );
        assert!(!state.given(Input::PointerMoved(Point::new(500.0, 300.0))));
        assert_eq!(sidebar_width(&state), Some(300.0), "no longer held");
        assert_eq!(state.shape(), PointerShape::Arrow);
        assert!(!state.given(LEFT_RELEASE), "nothing was held");
    }

    // The drag began on the edge and stays the edge's: nothing asks
    // what the pointer crosses on its way.
    #[test]
    fn a_held_edge_keeps_the_pointer_from_everything_it_crosses() {
        let mut state = with_tabs(2);
        assert!(!click(&mut state, ON_THE_EDGE));
        assert!(state.given(Input::PointerMoved(ON_THE_FIRST_ROW)));
        assert_eq!(hovered(&state), [], "no row is marked under a drag");
        assert_eq!(
            state.shape(),
            PointerShape::SplitAcross,
            "far from the edge"
        );
        point_at(&mut state, ON_THE_BUTTON);
        assert_eq!(said(&state).len(), 3, "the field, two rows, no tooltip");
        assert_eq!(
            washes(&state),
            [WASH],
            "the button's own, for a shown sidebar"
        );
        assert!(state.given(LEFT_RELEASE));
        assert_eq!(
            said(&state).len(),
            5,
            "let go on the button, its tooltip shows"
        );
    }

    #[test]
    fn the_window_losing_the_keyboard_lets_go_of_the_edge() {
        let mut state = holding_the_edge();
        assert!(state.given(Input::FocusLost));
        assert!(!state.given(Input::PointerMoved(Point::new(400.0, 300.0))));
        assert_eq!(sidebar_width(&state), Some(230.0));
        assert!(!state.given(Input::FocusLost), "nothing was held");
    }

    #[test]
    fn the_pointer_leaving_the_window_does_not_let_go_of_the_edge() {
        let mut state = holding_the_edge();
        assert!(!state.given(Input::PointerLeft));
        assert_eq!(state.shape(), PointerShape::SplitAcross);
        assert!(state.given(Input::PointerMoved(Point::new(180.0, 300.0))));
        assert_eq!(sidebar_width(&state), Some(180.0));
    }

    #[test]
    fn hiding_the_sidebar_while_its_edge_is_held_ends_the_drag() {
        let mut state = holding_the_edge();
        state.act(Action::ToggleSidebar);
        assert_eq!(state.shape(), PointerShape::Arrow);
        assert!(!state.given(Input::PointerMoved(Point::new(400.0, 300.0))));
        state.act(Action::ToggleSidebar);
        assert_eq!(sidebar_width(&state), Some(230.0));
    }

    #[test]
    fn a_press_on_the_edge_takes_the_caret_from_the_search_field() {
        let mut state = searching();
        assert!(click(&mut state, ON_THE_EDGE));
        assert_eq!(caret(&state), None);
    }

    // The sides of the line round the pane in focus: four while a
    // tab has more than one pane, none while it has one.
    fn outline_sides(state: &State) -> Vec<Rect> {
        let accent = state.theme.ui.pane_accent;
        state
            .drawn()
            .rects()
            .filter(|&(_, color)| color == accent)
            .map(|(rect, _)| rect)
            .collect()
    }

    // The main area is from 230 to 1000 across and 34 to 600 down.
    #[test]
    fn the_split_right_chord_splits_the_main_area_and_outlines_the_new_pane() {
        let mut state = flux();
        assert_eq!(outline_sides(&state), [], "one pane has no outline");
        assert!(press(&mut state, chord_of(Action::SplitRight)));
        assert_eq!(
            outline_sides(&state),
            [
                Rect::new(614.0, 34.0, 386.0, 1.0),
                Rect::new(614.0, 599.0, 386.0, 1.0),
                Rect::new(614.0, 34.0, 1.0, 566.0),
                Rect::new(999.0, 34.0, 1.0, 566.0),
            ],
            "the right half"
        );
        assert_eq!(ids(&state).len(), 1, "a split opens no tab");
    }

    #[test]
    fn the_split_down_chord_splits_the_pane_in_focus_and_outlines_the_one_below() {
        let mut state = flux();
        assert!(press(&mut state, chord_of(Action::SplitDown)));
        assert_eq!(
            outline_sides(&state),
            [
                Rect::new(230.0, 316.0, 770.0, 1.0),
                Rect::new(230.0, 599.0, 770.0, 1.0),
                Rect::new(230.0, 316.0, 1.0, 284.0),
                Rect::new(999.0, 316.0, 1.0, 284.0),
            ],
            "the lower half"
        );
    }

    #[test]
    fn the_panes_follow_the_sidebar_and_the_window() {
        let mut state = flux();
        state.act(Action::SplitRight);
        state.act(Action::ToggleSidebar);
        assert_eq!(
            outline_sides(&state).first(),
            Some(&Rect::new(499.0, 34.0, 501.0, 1.0)),
            "the main area is the window's whole width"
        );
        state.resize(Size::new(800.0, 400.0));
        assert_eq!(
            outline_sides(&state).first(),
            Some(&Rect::new(399.0, 34.0, 401.0, 1.0))
        );
    }

    #[test]
    fn the_close_pane_chord_closes_one_pane_of_several_and_the_tab_stays() {
        let mut state = flux();
        state.act(Action::SplitRight);
        assert!(press(&mut state, chord_of(Action::ClosePane)));
        assert_eq!(outline_sides(&state), [], "one pane again");
        assert_eq!(ids(&state).len(), 1);
        assert!(!state.quitting());
        assert!(press(&mut state, chord_of(Action::ClosePane)));
        assert!(state.quitting(), "the last pane of the last tab");
    }

    #[test]
    fn the_close_tab_chord_closes_a_tab_with_all_its_panes() {
        let mut state = with_tabs(2);
        state.act(Action::SplitRight);
        state.act(Action::SplitDown);
        let before = ids(&state);
        assert!(press(&mut state, chord_of(Action::CloseTab)));
        assert_eq!(ids(&state), [before[0]]);
        assert_eq!(outline_sides(&state), [], "the tab left has one pane");
    }

    #[test]
    fn each_tab_keeps_its_own_panes() {
        let mut state = with_tabs(2);
        state.act(Action::SplitRight);
        state.act(Action::PrevTab);
        assert_eq!(outline_sides(&state), [], "the first tab was not split");
        state.act(Action::NextTab);
        assert_eq!(outline_sides(&state).len(), 4);
    }

    // The left half of the main area, outlined: its right side is on
    // the line down the gap, from 608 to 622.
    const LEFT_HALF_OUTLINED: [Rect; 4] = [
        Rect::new(230.0, 34.0, 385.0, 1.0),
        Rect::new(230.0, 599.0, 385.0, 1.0),
        Rect::new(230.0, 34.0, 1.0, 566.0),
        Rect::new(614.0, 34.0, 1.0, 566.0),
    ];
    const IN_THE_LEFT_PANE: Point = Point::new(400.0, 300.0);
    const IN_THE_RIGHT_PANE: Point = Point::new(800.0, 300.0);

    #[test]
    fn an_arrow_with_the_leader_moves_the_focus_to_the_pane_that_way() {
        let mut state = flux();
        state.act(Action::SplitRight);
        let on_the_right = outline_sides(&state);
        assert!(press(&mut state, chord_of(Action::FocusPaneLeft)));
        assert_eq!(outline_sides(&state), LEFT_HALF_OUTLINED);
        let _nothing_lies_that_way = press(&mut state, chord_of(Action::FocusPaneLeft));
        assert_eq!(outline_sides(&state), LEFT_HALF_OUTLINED);
        assert!(press(&mut state, chord_of(Action::FocusPaneRight)));
        assert_eq!(outline_sides(&state), on_the_right);
    }

    #[test]
    fn up_and_down_move_the_focus_between_panes_one_over_the_other() {
        let mut state = flux();
        state.act(Action::SplitDown);
        let below = outline_sides(&state);
        assert!(press(&mut state, chord_of(Action::FocusPaneUp)));
        assert_eq!(
            outline_sides(&state).first(),
            Some(&Rect::new(230.0, 34.0, 770.0, 1.0)),
            "the upper half"
        );
        assert!(press(&mut state, chord_of(Action::FocusPaneDown)));
        assert_eq!(outline_sides(&state), below);
    }

    // The arrows go by where the panes are drawn, so with the sidebar
    // hidden they still find the pane beside.
    #[test]
    fn the_arrows_go_by_where_the_panes_lie_on_screen() {
        let mut state = hidden();
        state.act(Action::SplitRight);
        state.act(Action::SplitDown);
        state.act(Action::FocusPaneLeft);
        assert_eq!(
            outline_sides(&state).first(),
            Some(&Rect::new(0.0, 34.0, 500.0, 1.0)),
            "the left half of the whole window"
        );
    }

    // A on the left; on the right, B1 over B2, over C1 beside C2.
    // From A, B2 is straighter ahead and C1 is nearer: which is
    // nearest turns on the room's shape, so the arrows must go by
    // the room the panes are drawn in.
    #[test]
    fn which_pane_is_nearest_turns_on_the_shape_of_the_panes_room() {
        for (width, the_lower) in [(800.0, false), (1600.0, true)] {
            let mut state = hidden();
            state.resize(Size::new(width, 600.0));
            state.act(Action::SplitRight);
            state.act(Action::SplitDown);
            state.act(Action::SplitRight);
            state.act(Action::FocusPaneUp);
            state.act(Action::SplitDown);
            assert!(click(&mut state, Point::new(100.0, 300.0)), "onto A");
            state.act(Action::FocusPaneRight);
            let top = outline_sides(&state)[0].origin.y;
            assert_eq!(
                top > 300.0,
                the_lower,
                "{width} wide: the outline's top is at {top}"
            );
        }
    }

    #[test]
    fn a_split_cuts_the_pane_the_focus_was_moved_to() {
        let mut state = flux();
        state.act(Action::SplitRight);
        state.act(Action::FocusPaneLeft);
        state.act(Action::SplitDown);
        assert_eq!(
            outline_sides(&state).first(),
            Some(&Rect::new(230.0, 316.0, 385.0, 1.0)),
            "the lower left"
        );
    }

    #[test]
    fn a_click_on_a_pane_gives_it_the_focus() {
        let mut state = flux();
        state.act(Action::SplitRight);
        assert!(click(&mut state, IN_THE_LEFT_PANE));
        assert_eq!(outline_sides(&state), LEFT_HALF_OUTLINED);
        assert!(
            !click(&mut state, IN_THE_LEFT_PANE),
            "it has the focus already: nothing new to draw"
        );
        assert!(click(&mut state, IN_THE_RIGHT_PANE));
        assert_ne!(outline_sides(&state), LEFT_HALF_OUTLINED);
    }

    // The gap of a split right is from 608 to 622.
    const IN_THE_GAP: Point = Point::new(612.0, 300.0);

    fn holding_the_gap() -> State {
        let mut state = flux();
        state.act(Action::SplitRight);
        let _taken = click(&mut state, IN_THE_GAP);
        state
    }

    // True when the move drew something new.
    fn moved_to(state: &mut State, at: Point) -> bool {
        state.given(Input::PointerMoved(at))
    }

    #[test]
    fn a_press_in_the_gap_between_panes_moves_no_focus_and_draws_nothing_new() {
        let mut state = flux();
        state.act(Action::SplitRight);
        let before = state.drawn();
        assert!(!click(&mut state, IN_THE_GAP));
        assert_eq!(state.drawn(), before);
    }

    // Moved 100 to the right: the right pane, in focus, starts 100
    // further right, and so does the left side of its outline.
    #[test]
    fn a_gap_pressed_and_moved_follows_the_pointer_until_the_button_is_let_go() {
        let mut state = holding_the_gap();
        assert_eq!(outline_sides(&state)[0].origin.x, 614.0);
        assert!(moved_to(&mut state, Point::new(712.0, 300.0)));
        assert_eq!(outline_sides(&state)[0].origin.x, 714.0);
        assert!(
            !moved_to(&mut state, Point::new(712.0, 500.0)),
            "along the gap: nothing new to draw"
        );
        assert!(moved_to(&mut state, Point::new(512.0, 80.0)));
        assert_eq!(outline_sides(&state)[0].origin.x, 514.0);
        assert!(state.given(LEFT_RELEASE));
        assert!(!moved_to(&mut state, Point::new(800.0, 300.0)));
        assert_eq!(outline_sides(&state)[0].origin.x, 514.0, "let go: it stays");
    }

    #[test]
    fn a_dragged_gap_stays_where_it_was_put_while_panes_split_and_the_window_grows() {
        let mut state = holding_the_gap();
        let _moved = moved_to(&mut state, Point::new(712.0, 300.0));
        let _let_go = state.given(LEFT_RELEASE);
        state.act(Action::SplitDown);
        assert_eq!(outline_sides(&state)[0].origin.x, 714.0);
        state.resize(Size::new(2000.0, 600.0));
        let left = outline_sides(&state)[0].origin.x;
        assert!(left > 1300.0, "the same share of a wider room: {left}");
    }

    #[test]
    fn while_a_gap_is_held_nothing_else_is_under_the_pointer() {
        let mut state = holding_the_gap();
        assert!(moved_to(&mut state, ON_THE_BUTTON), "the gap moved");
        assert!(
            !said(&state).contains(&"Toggle sidebar".to_owned()),
            "no tooltip is shown under a drag"
        );
        assert_eq!(washes(&state), [WASH], "the sidebar shows, and no more");
        assert!(!state.given(LEFT_PRESS), "a second press is no one's");
    }

    #[test]
    fn the_window_losing_the_keyboard_lets_a_gap_go() {
        let mut state = holding_the_gap();
        assert!(state.given(Input::FocusLost));
        assert!(!moved_to(&mut state, Point::new(712.0, 300.0)));
        assert_eq!(outline_sides(&state)[0].origin.x, 614.0);
    }

    #[test]
    fn a_pane_closed_by_a_key_while_its_gap_is_held_ends_the_drag() {
        let mut state = holding_the_gap();
        state.act(Action::ClosePane);
        assert!(!moved_to(&mut state, Point::new(712.0, 300.0)));
        assert_eq!(state.shape(), PointerShape::Arrow);
        assert!(
            click(&mut state, ON_THE_SEARCH),
            "the pointer is free again"
        );
    }

    // The move that finds the gap gone is also the one that brings
    // the pointer, free again, onto the row.
    #[test]
    fn a_drag_ended_by_its_pane_closing_marks_what_the_pointer_comes_free_on() {
        let mut state = with_tabs(2);
        state.act(Action::SplitRight);
        let _taken = click(&mut state, IN_THE_GAP);
        state.act(Action::ClosePane);
        assert!(
            moved_to(&mut state, ON_THE_FIRST_ROW),
            "the row's mark is new"
        );
        assert_eq!(hovered(&state), [Rect::new(6.0, 74.0, 218.0, 32.0)]);
        assert!(!moved_to(&mut state, ON_THE_FIRST_ROW), "and drawn once");
    }

    #[test]
    fn the_pointer_is_resize_arrows_over_a_gap_the_way_the_gap_moves() {
        let mut state = flux();
        state.act(Action::SplitRight);
        assert!(!moved_to(&mut state, IN_THE_GAP), "nothing new to draw");
        assert_eq!(state.shape(), PointerShape::SplitAcross);
        assert!(!moved_to(&mut state, IN_THE_RIGHT_PANE));
        assert_eq!(state.shape(), PointerShape::Arrow);
        state.act(Action::SplitDown);
        // The right side's gap is from 310 to 324 down.
        assert!(!moved_to(&mut state, Point::new(800.0, 315.0)));
        assert_eq!(state.shape(), PointerShape::SplitDown);
    }

    #[test]
    fn a_held_gap_keeps_its_arrows_wherever_the_pointer_goes_until_let_go() {
        let mut state = holding_the_gap();
        let _moved = moved_to(&mut state, ON_THE_FIRST_ROW);
        assert_eq!(state.shape(), PointerShape::SplitAcross);
        let _let_go = state.given(LEFT_RELEASE);
        assert_eq!(state.shape(), PointerShape::Arrow, "on a row now");
    }

    #[test]
    fn the_pointer_moving_over_the_panes_draws_nothing_new() {
        let mut state = flux();
        state.act(Action::SplitRight);
        assert!(!state.given(Input::PointerMoved(IN_THE_LEFT_PANE)));
        assert!(!state.given(Input::PointerMoved(IN_THE_RIGHT_PANE)));
    }

    #[test]
    fn a_click_on_a_pane_takes_the_keys_from_the_search_field() {
        let mut state = flux();
        state.act(Action::SplitRight);
        assert!(click(&mut state, ON_THE_SEARCH));
        assert!(
            click(&mut state, IN_THE_RIGHT_PANE),
            "the pane has the focus already, and the caret still goes"
        );
        let typed = state.drawn();
        let _typing = press(
            &mut state,
            Chord::new(Modifiers::default(), KeySpec::Char('a')),
        );
        assert_eq!(state.drawn(), typed, "the field no longer has the keys");
    }

    // The main area is 566 high: halves of 276, then 131, then 58.5,
    // which is under the 80 a pane may be.
    #[test]
    fn a_split_that_would_leave_panes_too_small_is_refused_and_the_log_says_why() {
        let mut state = flux();
        state.act(Action::SplitDown);
        state.act(Action::SplitDown);
        let before = state.drawn();
        let refused = Instant::now();
        let ((), lines) = logged(|| state.run(Action::SplitDown, refused));
        assert_eq!(
            at(&lines, Level::Warn),
            ["no split: the pane in focus is too small to split"]
        );
        assert_eq!(
            state.draw_list(&HalfItsSize, refused + SHOWN_FOR),
            before,
            "but for the notice, nothing changed"
        );
        let ((), across) = logged(|| state.act(Action::SplitRight));
        assert!(
            at(&across, Level::Warn).is_empty(),
            "across, it has the room: {across:?}"
        );
    }

    // A narrow window's main area has no room for two panes side by
    // side; made wider, the same pane splits.
    #[test]
    fn whether_a_pane_can_split_goes_by_the_room_it_has_on_screen() {
        let mut state = flux();
        state.resize(Size::new(500.0, 600.0));
        state.act(Action::SplitRight);
        assert_eq!(outline_sides(&state), [], "270 points: 128 each");
        state.act(Action::ToggleSidebar);
        state.act(Action::SplitRight);
        assert_eq!(outline_sides(&state).len(), 4, "500 points: 243 each");
    }

    #[test]
    fn the_sixty_fifth_tab_is_refused_and_the_log_says_why() {
        let mut state = with_tabs(64);
        let ((), lines) = logged(|| state.act(Action::NewTab));
        assert_eq!(
            at(&lines, Level::Warn),
            ["no new tab: 64 tabs are open, the most there may be"]
        );
        assert_eq!(ids(&state).len(), 64);
    }

    #[test]
    fn the_quit_chord_quits() {
        let mut state = flux();
        let _drawn = press(&mut state, chord_of(Action::Quit));
        assert!(state.quitting());
    }

    #[test]
    fn a_line_picked_in_the_menu_bar_does_what_its_key_does() {
        for action in Action::ALL {
            let mut by_key = flux();
            let _drawn = press(&mut by_key, chord_of(*action));
            let mut by_menu = flux();
            assert!(by_menu.pick(*action, Instant::now()), "{action:?} draws");
            assert_eq!(by_menu.drawn(), by_key.drawn(), "{action:?}");
            assert_eq!(by_menu.quitting(), by_key.quitting(), "{action:?}");
            assert_eq!(by_menu.mux, by_key.mux, "{action:?}");
        }
    }

    #[test]
    fn a_line_whose_key_is_unbound_still_runs_from_the_menu_bar() {
        let (keymap, _problems) =
            Keymap::defaults().with_overrides(&[("new_tab".to_owned(), String::new())]);
        assert_eq!(keymap.chord_for(Action::NewTab), None);
        let mut state = flux();
        state.keymap = keymap;
        assert!(state.pick(Action::NewTab, Instant::now()));
        assert_eq!(state.mux.tabs().len(), 2);
    }

    // The system may send one press of Cmd+T as the key, as the
    // menu's pick, or as both.
    #[test]
    fn a_chord_sent_as_a_key_and_as_a_pick_runs_its_action_once() {
        let pressed = Instant::now();
        let soon = pressed + Duration::from_millis(5);
        let chord = chord_of(Action::NewTab);

        let mut key_first = flux();
        assert!(!key_first.given(Input::Modifiers(chord.modifiers)));
        assert!(key_first.input(key_of(chord), &HalfItsSize, pressed));
        assert!(!key_first.pick(Action::NewTab, soon), "nothing new to draw");
        assert_eq!(key_first.mux.tabs().len(), 2, "one press, one tab");

        let mut pick_first = flux();
        assert!(!pick_first.given(Input::Modifiers(chord.modifiers)));
        assert!(pick_first.pick(Action::NewTab, pressed));
        assert!(!pick_first.input(key_of(chord), &HalfItsSize, soon));
        assert_eq!(pick_first.mux.tabs().len(), 2, "one press, one tab");
    }

    #[test]
    fn the_same_chord_pressed_again_later_runs_again() {
        let pressed = Instant::now();
        let chord = chord_of(Action::NewTab);
        let mut state = flux();
        assert!(!state.given(Input::Modifiers(chord.modifiers)));
        assert!(state.input(key_of(chord), &HalfItsSize, pressed));
        assert!(state.pick(Action::NewTab, pressed + SAME_PRESS));
        assert_eq!(state.mux.tabs().len(), 3);
    }

    const TOO_SMALL: &str = "the pane in focus is too small to split";

    // A split down refused at `at`: the third, in a window this high.
    fn refused_a_split(at: Instant) -> State {
        let mut state = flux();
        state.act(Action::SplitDown);
        state.act(Action::SplitDown);
        state.run(Action::SplitDown, at);
        state
    }

    fn said_at(state: &State, at: Instant) -> Vec<String> {
        state
            .draw_list(&HalfItsSize, at)
            .texts()
            .map(|text| text.content.clone())
            .collect()
    }

    #[test]
    fn a_split_refused_is_said_on_screen_for_four_seconds() {
        let t0 = Instant::now();
        let state = refused_a_split(t0);
        let pill = state.theme.ui.notice_bg;
        let pills = |at| {
            let list = state.draw_list(&HalfItsSize, at);
            list.rects().filter(|&(_, color)| color == pill).count()
        };
        let shown = t0 + Duration::from_secs(3);
        assert!(said_at(&state, t0).contains(&TOO_SMALL.to_owned()));
        assert!(said_at(&state, shown).contains(&TOO_SMALL.to_owned()));
        assert_eq!(pills(shown), 1);
        assert!(!said_at(&state, t0 + SHOWN_FOR).contains(&TOO_SMALL.to_owned()));
        assert_eq!(pills(t0 + SHOWN_FOR), 0);
    }

    #[test]
    fn a_tab_refused_is_said_on_screen_too() {
        let mut state = with_tabs(64);
        let t0 = Instant::now();
        state.run(Action::NewTab, t0);
        let words = "64 tabs are open, the most there may be".to_owned();
        assert!(said_at(&state, t0).contains(&words));
    }

    #[test]
    fn a_split_refused_by_its_key_is_said_at_the_moment_of_the_key() {
        let mut state = flux();
        state.act(Action::SplitDown);
        state.act(Action::SplitDown);
        let chord = chord_of(Action::SplitDown);
        let _modifiers = state.given(Input::Modifiers(chord.modifiers));
        let KeySpec::Named(named) = chord.key else {
            panic!("the split chord is a named key");
        };
        let key = Input::Key(KeyInput {
            logical: Key::Named(named),
            unmodified: Key::Named(named),
            text: None,
            press: Press::Pressed,
            repeat: false,
        });
        let t0 = Instant::now();
        assert!(state.input(key, &HalfItsSize, t0), "the notice is new");
        assert_eq!(state.next_wake(t0), Some(t0 + SHOWN_FOR));
    }

    #[test]
    fn the_clock_takes_a_notice_down_once_and_says_when_it_will() {
        let t0 = Instant::now();
        let mut state = refused_a_split(t0);
        let shown = t0 + Duration::from_secs(3);
        assert_eq!(state.next_wake(t0), Some(t0 + SHOWN_FOR));
        assert!(!state.tick(shown), "still up: nothing new to draw");
        assert_eq!(state.next_wake(shown), Some(t0 + SHOWN_FOR));
        assert!(state.tick(t0 + SHOWN_FOR), "it came down");
        assert!(!state.tick(t0 + SHOWN_FOR), "once");
        assert_eq!(state.next_wake(t0 + SHOWN_FOR), None);
    }

    #[test]
    fn a_second_refusal_starts_the_notices_time_again() {
        let t0 = Instant::now();
        let mut state = refused_a_split(t0);
        let again = t0 + Duration::from_secs(3);
        state.run(Action::SplitDown, again);
        assert_eq!(state.next_wake(again), Some(again + SHOWN_FOR));
        assert!(
            !state.tick(t0 + SHOWN_FOR),
            "the first one's time is not its"
        );
        assert!(said_at(&state, t0 + SHOWN_FOR).contains(&TOO_SMALL.to_owned()));
    }

    #[test]
    fn with_nothing_said_the_clock_changes_nothing_and_there_is_nothing_to_wake_for() {
        let mut state = flux();
        let now = Instant::now();
        assert!(!state.tick(now));
        assert_eq!(state.next_wake(now), None);
        state.act(Action::SplitDown);
        assert_eq!(state.next_wake(now), None, "a split that was made");
    }
}
