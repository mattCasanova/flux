use std::time::Instant;

use flux_drawlist::DrawList;
use flux_font::Measure;
use flux_input::{Button, Input, PointerShape, Press};
use flux_keys::Action;
use flux_math::{Rect, Size};
use flux_mux::Mux;
use flux_theme::Theme;
use flux_views::Sidebar;

use self::door::Door;
use self::state::State;
use crate::handed::Handed;
use crate::news::News;

mod actions;
mod door;
mod keys;
mod news;
mod panes;
mod paste;
mod pointer;
mod refusal;
mod scene;
mod state;
mod way_out;
mod wheel;
mod window;

pub use self::state::{StateStart, WindowShape};

// What drives the app, with no window and no GPU, so a test drives
// it the way the window does: inputs in, a draw list out. It routes
// and holds no rules of its own, and no state either: all Flux knows
// is the `State` (`state.rs`), which it reaches only through the
// door (`door.rs`), to read, or to change and have the panes kept
// after. Each kind of input has a file beside those two that says
// where it goes next, so this one stays the first switch and no
// more.
//
// The door is its one field, and stays so. A field with state of its
// own beside the door would be changed with no keep after, and the
// compiler would say nothing: a new area's state is a field of
// `State`.
#[derive(Debug)]
pub struct Router {
    door: Door,
}

impl Router {
    #[must_use]
    pub fn new(start: StateStart, handed: Handed<'_>) -> Self {
        Self {
            door: Door::new(start, handed),
        }
    }

    #[must_use]
    pub const fn theme(&self) -> &Theme {
        &self.door.state().theme
    }

    #[must_use]
    pub const fn tabs(&self) -> &Mux {
        &self.door.state().mux
    }

    #[must_use]
    pub const fn sidebar(&self) -> &Sidebar {
        &self.door.state().sidebar
    }

    pub fn resize(&mut self, size: Size, handed: Handed<'_>) {
        let _told = self.door.change(handed, |state| {
            state.window.size = size;
            true
        });
    }

    // True when what is drawn has changed.
    #[must_use]
    pub fn input(&mut self, input: Input, handed: Handed<'_>) -> bool {
        self.door
            .change(handed, |state| switch(state, input, handed))
    }

    // A line picked in the menu bar, by the mouse or by its key. It
    // does what its key does. True when what is drawn has changed.
    #[must_use]
    pub fn pick(&mut self, action: Action, handed: Handed<'_>) -> bool {
        self.door
            .change(handed, |state| keys::pick(state, action, handed))
    }

    // What a thread other than the one that draws had to tell, at
    // the moment the engine took it. True when what is drawn has
    // changed.
    #[must_use]
    pub fn hear(&mut self, news: News, handed: Handed<'_>) -> bool {
        self.door
            .change(handed, |state| news::hear(state, news, handed.now))
    }

    // Every way to do something that has a name ends here: a key, a
    // button, a line of the menu bar, and later the command palette.
    pub fn run(&mut self, action: Action, handed: Handed<'_>) {
        let _filled = self.door.change(handed, |state| {
            actions::run(state, action, handed);
            true
        });
    }

    #[must_use]
    pub fn draw_list(&self, handed: Handed<'_>) -> DrawList {
        scene::draw_list(self.door.state(), handed)
    }

    pub fn pointer_shape(&self, text: &dyn Measure) -> PointerShape {
        pointer::shape(self.door.state(), text)
    }

    // Where the caret of whatever has the keys is, for the system's
    // input methods. None while nothing has them.
    pub fn caret_area(&self, text: &dyn Measure) -> Option<Rect> {
        scene::caret_area(self.door.state(), text)
    }

    // What the clock alone has changed since the last look: a notice
    // whose time is up comes down. True when what is drawn changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        self.door.expire_notices(now)
    }

    // The next moment the clock alone will change what is drawn.
    #[must_use]
    pub fn next_wake(&self, now: Instant) -> Option<Instant> {
        self.door.state().notices.deadline(now)
    }

    #[must_use]
    pub const fn quitting(&self) -> bool {
        self.door.state().quitting
    }

    // None while its edge is held: a width on its way to another is
    // not yet one to keep.
    #[must_use]
    pub const fn sidebar_width_at_rest(&self) -> Option<f32> {
        let sidebar = self.sidebar();
        if sidebar.holds_pointer() {
            None
        } else {
            Some(sidebar.width())
        }
    }
}

// The first switch: what kind of input this is. True when what is
// drawn has changed.
fn switch(state: &mut State, input: Input, handed: Handed<'_>) -> bool {
    let text = handed.text;
    match input {
        Input::Key(key) => keys::key(state, &key, handed),
        Input::Composing(composing) => keys::composing(state, &composing),
        Input::Composed(composed) => keys::composed(state, &composed),
        Input::Modifiers(modifiers) => {
            state.modifiers = modifiers;
            false
        }
        Input::PointerMoved(point) => pointer::moved(state, Some(point), text),
        Input::PointerLeft => pointer::moved(state, None, text),
        Input::Button {
            button: Button::Left,
            press: Press::Pressed,
        } => pointer::press(state, handed),
        // What was held is let go, and what is under the pointer
        // is marked again.
        Input::Button {
            button: Button::Left,
            press: Press::Released,
        } => pointer::let_go(state),
        Input::FocusGained => window::gained_keyboard(state),
        Input::FocusLost => window::lost_keyboard(state),
        // A new scale: the layout is in points and stays, and the
        // renderer draws it again at the new size; the terminal's
        // cell is another number of points, which each pane's
        // shell is told of when the panes are kept, after this.
        // Shown: macOS gives no frame to draw into until the window
        // is on screen, so the first frames at launch are lost, and
        // it is drawn again.
        Input::Scale(_) | Input::Shown => true,
        Input::QuitRequested => {
            way_out::quit(state);
            false
        }
        Input::Wheel(wheel) => wheel::turned(state, wheel, text),
        Input::Button { .. } | Input::Hidden => false,
    }
}
