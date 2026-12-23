use std::fmt;
use std::path::PathBuf;
use std::time::Instant;

use flux_config::Sidebar as SidebarSettings;
use flux_drawlist::DrawList;
use flux_font::Measure;
use flux_input::{Button, Input, KeyInput, Modifiers, Press};
use flux_keys::{Action, Keymap};
use flux_math::{Point, Rect, Size};
use flux_mux::{Axis, Mux, Step, Toward};
use flux_notices::{Notice, Notices};
use flux_theme::Theme;
use flux_views::{Context, Hit, MainArea, Root, Sidebar, View};

use crate::menu_link::MenuLink;

mod pointer;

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

    #[must_use]
    pub const fn tabs(&self) -> &Mux {
        &self.mux
    }

    #[must_use]
    pub const fn sidebar(&self) -> &Sidebar {
        &self.sidebar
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
