use std::time::Instant;

use flux_config::Change;
use flux_drawlist::DrawList;
use flux_input::{Button, Input, PointerShape, Press};
use flux_keys::Action;
use flux_math::{Rect, Size};
use flux_mux::{Layout, Mux};
use flux_theme::Theme;
use flux_views::Sidebar;

use self::door::Door;
use self::state::State;
use crate::handed::Handed;
use crate::live::FaceNamed;
use crate::news::News;
use crate::theme_files::ThemeJob;

mod actions;
mod as_left;
mod bars;
mod blink;
mod block_keys;
mod block_menu;
mod clock;
mod colors;
mod deeds;
mod door;
mod editing;
mod foot;
mod keys;
mod live;
mod mouse;
mod news;
mod noticed;
mod over;
mod page;
mod panes;
mod paste;
mod pointer;
mod rail;
mod refusal;
mod scene;
mod scroll_keys;
mod selecting;
mod state;
mod tab_buttons;
mod tab_menu;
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
        let tabs = Mux::new(start.home.clone());
        Self {
            door: Door::new(start, tabs, handed),
        }
    }

    // With the tabs a picture holds and not one new tab: each pane is
    // new, and the keep starts a shell in each.
    #[must_use]
    pub fn with_tabs(start: StateStart, pictured: &Layout, handed: Handed<'_>) -> Self {
        let tabs = Mux::restored(pictured).unwrap_or_else(|error| {
            log::error!(
                "the tabs Flux closed with cannot be built again, and it opens one new tab: {}",
                flux_log::chain(&error)
            );
            Mux::new(start.home.clone())
        });
        Self {
            door: Door::new(start, tabs, handed),
        }
    }

    // A picture of the tabs for Flux to open with another time. None
    // where there is none to come back to, and while `[session] restore`
    // is off.
    #[must_use]
    pub fn layout(&self) -> Option<Layout> {
        page::tabs_but_its_own(self.door.state())
    }

    #[must_use]
    pub fn theme(&self) -> &Theme {
        over::theme(self.door.state())
    }

    #[must_use]
    pub const fn tabs(&self) -> &Mux {
        &self.door.state().mux
    }

    #[must_use]
    pub const fn sidebar(&self) -> &Sidebar {
        &self.door.state().sidebar
    }

    // A thing's menu was let down from a place in the window as it was:
    // it closes.
    pub fn resize(&mut self, size: Size, handed: Handed<'_>) {
        let _told = self.door.change(handed, |state| {
            state.window.size = size;
            let _closed = state.over.close_what_is_hung();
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
            .change(handed, |state| news::hear(state, news, handed))
    }

    // Every way to do something that has a name ends here: a key, a
    // button, a line of the menu bar, and later the command palette.
    pub fn run(&mut self, action: Action, handed: Handed<'_>) {
        let _filled = self.door.change(handed, |state| {
            actions::run(state, action, handed);
            true
        });
    }

    // The terminal's font the window is to have. It is the renderer's,
    // which the router never meets: the engine asks after every change,
    // tells the renderer of another, and then says so (`cell_changed`).
    #[must_use]
    pub const fn face(&self) -> &FaceNamed {
        &self.door.state().face
    }

    // The renderer has another font, so a cell is another size. Nothing
    // here changes: the keep that ends every change tells each shell the
    // size its pane has now. True when what is drawn has changed.
    pub fn cell_changed(&mut self, handed: Handed<'_>) -> bool {
        self.door.change(handed, |_| true)
    }

    // What a press on the settings page asked to have saved, each line of
    // the file once: the engine hands them to whoever writes the file.
    pub fn asked_to_save(&mut self) -> Vec<Change> {
        self.door.asked_to_save()
    }

    // What a color set on the settings page asks of the themes folder:
    // the engine hands each to whoever writes themes.
    pub fn asked_of_the_themes(&mut self) -> Vec<ThemeJob> {
        self.door.asked_of_the_themes()
    }

    #[must_use]
    pub fn draw_list(&self, handed: Handed<'_>) -> DrawList {
        scene::draw_list(self.door.state(), handed)
    }

    pub fn pointer_shape(&self, handed: Handed<'_>) -> PointerShape {
        pointer::shape(self.door.state(), handed)
    }

    // What the window is to be called: as the tab in front is. None
    // with no tab.
    #[must_use]
    pub fn window_title(&self) -> Option<String> {
        scene::window_title(self.door.state())
    }

    // Where the caret of whatever has the keys is, for the system's
    // input methods. None while nothing has them.
    pub fn caret_area(&self, handed: Handed<'_>) -> Option<Rect> {
        scene::caret_area(self.door.state(), handed)
    }

    // What the clock alone has changed since the last look
    // (`clock.rs`). True when what is drawn changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        self.door.tick(now)
    }

    // The next moment the clock alone will change what is drawn.
    #[must_use]
    pub fn next_wake(&self, now: Instant) -> Option<Instant> {
        clock::next_wake(self.door.state(), now)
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
    match input {
        Input::Key(key) => keys::key(state, &key, handed),
        Input::Composing(composing) => keys::composing(state, &composing),
        Input::Composed(composed) => keys::composed(state, &composed),
        Input::Modifiers(modifiers) => {
            state.modifiers = modifiers;
            false
        }
        Input::PointerMoved(point) => pointer::moved(state, Some(point), handed),
        Input::PointerLeft => pointer::moved(state, None, handed),
        Input::Button {
            button: Button::Left,
            press: Press::Pressed,
        } => pointer::press(state, handed),
        // What was held is let go, and what is under the pointer
        // is marked again.
        Input::Button {
            button: Button::Left,
            press: Press::Released,
        } => pointer::let_go(state, handed),
        Input::Button {
            button: Button::Right,
            press: Press::Pressed,
        } => pointer::right_press(state, handed),
        Input::FocusGained => window::gained_keyboard(state),
        Input::FocusLost => window::lost_keyboard(state, handed),
        // A new scale: the layout is in points and stays, and the
        // renderer draws it again at the new size; the terminal's
        // cell is another number of points, which each pane's
        // shell is told of when the panes are kept, after this.
        Input::Scale(_) => true,
        // macOS gives no frame to draw into until the window is on
        // screen, so the first frames at launch are lost, and it is
        // drawn again.
        Input::Shown => {
            bars::window_seen(state, true);
            true
        }
        Input::Hidden => {
            bars::window_seen(state, false);
            false
        }
        Input::QuitRequested => {
            way_out::quit(state);
            false
        }
        Input::Wheel(wheel) => wheel::turned(state, wheel, handed),
        Input::Dropped(dropped) => {
            paste::dropped(state, &dropped, handed);
            true
        }
        Input::Button { .. } => false,
    }
}
