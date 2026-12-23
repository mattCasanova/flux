use std::fmt;
use std::path::PathBuf;
use std::time::Instant;

use flux_config::Sidebar as SidebarSettings;
use flux_drawlist::DrawList;
use flux_font::{Font, Measure};
use flux_input::{Button, Input, Modifiers, PointerShape, Press};
use flux_keys::{Action, Keymap};
use flux_math::{Padding, Point, Rect, Size};
use flux_mux::Mux;
use flux_notices::{Notice, Notices};
use flux_theme::Theme;
use flux_views::{MainArea, Sidebar};

use crate::contents::Contents;
use crate::handed::Handed;
use crate::menu_link::MenuLink;
use crate::news::News;
use crate::shell::MakeShell;

mod actions;
mod keys;
mod news;
mod pointer;
mod scene;

// What the views need of the window: its size, and how much of its
// top left the system's own buttons cover.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowShape {
    pub size: Size,
    pub buttons_width: f32,
}

// What a state is made from: the window as it opened, what the
// settings say, the home folder, and who makes a pane's shell.
#[derive(Debug)]
pub struct StateStart {
    pub window: WindowShape,
    pub keymap: Keymap,
    pub home: Option<PathBuf>,
    pub theme: Theme,
    pub sidebar: SidebarSettings,
    // The room kept clear round the panes: `[window]`'s padding.
    pub padding: Padding,
    // The terminal's text: the settings' size, weight and style.
    pub terminal: Font,
    pub shells: Box<dyn MakeShell>,
}

// Everything Flux knows, with no window and no GPU, so a test drives
// it the way the window does: inputs in, a draw list out. It routes
// and holds no rules of its own: an input goes to the part it belongs
// to (the mux, the sidebar), which keeps its own state to itself.
// Each kind of input has a file under `state/` that says where it
// goes next, so this one stays the first switch and no more.
#[derive(Debug)]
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
    contents: Contents,
}

impl State {
    // The first pane starts at home, as the old Flux's shell did.
    #[must_use]
    pub fn new(start: StateStart, text: &dyn Measure) -> Self {
        let mut state = Self {
            window: start.window,
            pointer: None,
            modifiers: Modifiers::default(),
            keymap: start.keymap,
            mux: Mux::new(start.home.clone()),
            home: start.home,
            theme: start.theme,
            sidebar: Sidebar::new(start.sidebar.shown, start.sidebar.width),
            main_area: MainArea::new(start.padding),
            notices: Notices::new(),
            menu: MenuLink::new(),
            quitting: false,
            contents: Contents::new(start.terminal, start.shells),
        };
        let _made = state.keep_panes(text);
        state
    }

    // What fills the panes is brought back in step with the mux and
    // with the layout. No place that opens or closes a pane, or
    // changes a pane's room, says so: every way to change the state
    // (`new` and each public method that takes `&mut self`, but
    // `tick`, which only takes a notice down) ends here, and what
    // changed is read from the mux and the layout as they then are.
    // A new public method that takes `&mut self` must end here too.
    // The compiler does not hold it to that: the walk in
    // `tests/flux_engine_tests/shells_walk.rs` does, which calls
    // every one of them in a random order and checks each pane's
    // shell after each call, so the new method is added to it.
    // True when what a pane shows changed.
    fn keep_panes(&mut self, text: &dyn Measure) -> bool {
        let room = scene::panes_room(self);
        self.contents.keep(&self.mux, room, text)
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

    pub fn resize(&mut self, size: Size, text: &dyn Measure) {
        self.window.size = size;
        let _told = self.keep_panes(text);
    }

    // True when what is drawn has changed.
    #[must_use]
    pub fn input(&mut self, input: Input, handed: Handed<'_>) -> bool {
        let text = handed.text;
        let changed = match input {
            Input::Key(key) => keys::key(self, &key, handed),
            Input::Composing(composing) => keys::composing(self, &composing),
            Input::Composed(composed) => keys::composed(self, &composed),
            Input::Modifiers(modifiers) => {
                self.modifiers = modifiers;
                false
            }
            Input::PointerMoved(point) => pointer::moved(self, Some(point), text),
            Input::PointerLeft => pointer::moved(self, None, text),
            Input::Button {
                button: Button::Left,
                press: Press::Pressed,
            } => pointer::press(self, handed),
            // What was held is let go, and what is under the pointer
            // is marked again. The window losing the keyboard lets go
            // too: the button's release may go to another window.
            Input::Button {
                button: Button::Left,
                press: Press::Released,
            }
            | Input::FocusLost => pointer::let_go(self),
            // A new scale: the layout is in points and stays, and the
            // renderer draws it again at the new size; the terminal's
            // cell is another number of points, which each pane's
            // shell is told of below. Shown: macOS gives
            // no frame to draw into until the window is on screen, so the
            // first frames at launch are lost, and it is drawn again.
            Input::Scale(_) | Input::Shown => true,
            Input::QuitRequested => {
                self.quit();
                false
            }
            Input::Button { .. } | Input::Wheel(_) | Input::FocusGained | Input::Hidden => false,
        };
        self.keep_panes(text) || changed
    }

    // A line picked in the menu bar, by the mouse or by its key. It
    // does what its key does. True when what is drawn has changed.
    #[must_use]
    pub fn pick(&mut self, action: Action, handed: Handed<'_>) -> bool {
        let changed = keys::pick(self, action, handed);
        self.keep_panes(handed.text) || changed
    }

    // What a thread other than the one that draws had to tell, at
    // the moment the engine took it. True when what is drawn has
    // changed.
    #[must_use]
    pub fn hear(&mut self, news: News, handed: Handed<'_>) -> bool {
        let changed = news::hear(self, news, handed.now);
        self.keep_panes(handed.text) || changed
    }

    // Every way to do something that has a name ends here: a key, a
    // button, a line of the menu bar, and later the command palette.
    pub fn run(&mut self, action: Action, handed: Handed<'_>) {
        actions::run(self, action, handed);
        let _filled = self.keep_panes(handed.text);
    }

    #[must_use]
    pub fn draw_list(&self, handed: Handed<'_>) -> DrawList {
        scene::draw_list(self, handed)
    }

    pub fn pointer_shape(&self, text: &dyn Measure) -> PointerShape {
        pointer::shape(self, text)
    }

    // Where the caret of whatever has the keys is, for the system's
    // input methods. None while nothing has them.
    pub fn caret_area(&self, text: &dyn Measure) -> Option<Rect> {
        scene::caret_area(self, text)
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

    // A thing asked for and not done is said on screen, in the words
    // of whatever refused it, and in the log, where `what` says what
    // was not done.
    fn refuse(&mut self, what: &str, why: &dyn fmt::Display, now: Instant) {
        log::warn!("{what}: {why}");
        self.warn(why, now);
    }

    // On screen and no more: for what is in the log already.
    fn warn(&mut self, why: &dyn fmt::Display, now: Instant) {
        self.notices.say(Notice::warning(why.to_string()), now);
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
}
