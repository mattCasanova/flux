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
pub struct WindowShape {
    pub size: Size,
    pub buttons_width: f32,
}

// Everything Flux knows, with no window and no GPU, so a test drives
// it the way the window does: inputs in, a draw list out. It routes
// and holds no rules of its own: an input goes to the part it belongs
// to (the mux, the sidebar), which keeps its own state to itself.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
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
    #[must_use]
    pub fn new(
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

    #[must_use]
    pub const fn theme(&self) -> &Theme {
        &self.theme
    }

    pub const fn resize(&mut self, size: Size) {
        self.window.size = size;
    }

    // True when what is drawn has changed. `text` measures for the
    // layout, here as in `draw_list`, so a click lands on what is drawn.
    // `now` is the moment of the input: the state never asks the time.
    #[must_use]
    pub fn input(&mut self, input: Input, text: &dyn Measure, now: Instant) -> bool {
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
    pub fn pick(&mut self, action: Action, now: Instant) -> bool {
        self.menu.menu_may_run(action, now) && {
            self.run(action, now);
            true
        }
    }

    // Every way to do something that has a name ends here: a key, a
    // button, a line of the menu bar, and later the command palette.
    pub fn run(&mut self, action: Action, now: Instant) {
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
    pub fn tick(&mut self, now: Instant) -> bool {
        self.notices.expire(now)
    }

    // The next moment the clock alone will change what is drawn.
    #[must_use]
    pub fn next_wake(&self, now: Instant) -> Option<Instant> {
        self.notices.deadline(now)
    }

    fn focus_toward(&mut self, toward: Toward) {
        self.mux.focus_toward(toward, self.panes_room());
    }

    #[must_use]
    pub const fn quitting(&self) -> bool {
        self.quitting
    }

    // Every way out comes through here, so this is where Flux will ask
    // first while a program runs.
    fn quit(&mut self) {
        log::info!("quitting");
        self.quitting = true;
    }

    pub fn draw_list(&self, text: &dyn Measure, now: Instant) -> DrawList {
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
    #[must_use]
    pub const fn sidebar_width_at_rest(&self) -> Option<f32> {
        if self.sidebar.holds_pointer() {
            None
        } else {
            Some(self.sidebar.width())
        }
    }

    // The old Flux's: the resize arrows over the sidebar's edge or a
    // gap between panes, and for as long as one is held, wherever the
    // pointer goes.
    pub fn pointer_shape(&self, text: &dyn Measure) -> PointerShape {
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

    use flux_config::{Config, Sidebar};
    use flux_drawlist::DrawList;
    use flux_font::{Font, Measure};
    use flux_input::{Button, Input, Key, KeyInput, Modifiers, NamedKey, Press};
    use flux_keys::{Action, Chord, KeySpec, Keymap};
    use flux_math::{Point, Rect, Size};
    use flux_mux::{Tab, TabId};
    use flux_testlog::{at, logged};
    use flux_theme::{DEFAULT_THEME, Theme, Themes};
    use log::Level;

    use super::{State, WindowShape};
    use crate::constants::SAME_PRESS;

    // Made up, so the tests need no font: each character is as wide as
    // half the font's size.
    #[derive(Clone, Copy, Debug)]
    struct HalfItsSize;

    impl Measure for HalfItsSize {
        fn width(&self, content: &str, font: Font) -> f32 {
            let count = u16::try_from(content.chars().count()).unwrap_or(u16::MAX);
            f32::from(count) * font.size / 2.0
        }
    }

    const HOME: &str = "/Users/someone";
    // A Mac's: its three buttons cover the title bar's first 78 points.
    const WINDOW: WindowShape = WindowShape {
        size: Size::new(1000.0, 600.0),
        buttons_width: 78.0,
    };
    const ON_THE_WINDOWS_BUTTONS: Point = Point::new(20.0, 17.0);
    const IN_THE_MAIN_AREA: Point = Point::new(600.0, 300.0);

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

    const LEFT_PRESS: Input = Input::Button {
        button: Button::Left,
        press: Press::Pressed,
    };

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
}
