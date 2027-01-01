use std::path::Path;
use std::time::Instant;

use flux_drawlist::Icon;
use flux_input::{Composing, Key, KeyInput, Modifiers, NamedKey, Press};
use flux_math::Rect;
use flux_mux::{Mux, Tab};

use crate::constants::{SEARCH_PLACEHOLDER, SIDEBAR_DRAG_WIDTHS};
use crate::frames::Frames;
use crate::hit::{Hit, SidebarHit};
use crate::line_edit::Answer;
use crate::text_field::TextField;
use crate::view::Context;

use self::form::Form;
use self::reveal::End;

mod bar;
mod buttons;
mod card;
mod draw;
mod form;
mod found;
mod reveal;
mod rows;
mod words;

pub(crate) use self::card::TabCard;
pub(crate) use self::draw::tooltip;
pub use self::form::SidebarForm;

// The sidebar, one object: it holds which form it is in, how wide it
// is in full and its search field; it says what a press or a key on
// it does; and it draws itself (`draw.rs`), a head and then a row a
// tab. The tabs are the mux's: it reads them at each draw and keeps
// none. The engine's `State` owns one, and its router routes to it;
// nothing else reaches its fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Sidebar {
    form: Form,
    // The full panel's, in every form.
    width: f32,
    // Whether a rail slides, or jumps.
    animate: bool,
    // Its edge is held: from a press on it until the button is let
    // go, every move of the pointer is the edge's.
    edge_held: bool,
    search: TextField,
}

impl Sidebar {
    #[must_use]
    pub const fn new(form: SidebarForm, width: f32) -> Self {
        Self {
            form: Form::of(form),
            width,
            animate: true,
            edge_held: false,
            search: TextField::new(
                Icon::Search,
                SEARCH_PLACEHOLDER,
                Hit::Sidebar(SidebarHit::Search),
            ),
        }
    }

    // What a tab is called: in its row, and on the window it is in front
    // of.
    #[must_use]
    pub fn tab_name(tab: &Tab, frames: &dyn Frames, home: Option<&Path>) -> String {
        rows::name(tab, frames, home)
    }

    #[must_use]
    pub const fn with_animate(mut self, animate: bool) -> Self {
        self.animate = animate;
        self
    }

    #[must_use]
    pub const fn shown(&self) -> bool {
        self.form.shown()
    }

    #[must_use]
    pub const fn form(&self) -> SidebarForm {
        self.form.named()
    }

    #[must_use]
    pub const fn animates(&self) -> bool {
        self.animate
    }

    // How much of the window's width it takes from the panes: a
    // rail's own, however far it is open, so no pane moves for it.
    #[must_use]
    pub const fn room(&self) -> f32 {
        self.form.room(self.width)
    }

    // How wide it is drawn at a moment: an open rail lies over the
    // panes.
    pub(crate) fn drawn_width(&self, now: Instant) -> f32 {
        self.form.drawn_width(self.width, now)
    }

    // How far across the pointer is its own: what opens a rail and
    // keeps it open, and what a press, the wheel and the pointer's
    // shape go by. A rail on its way open has its full width at once:
    // its edge goes far between two frames, and a press a little
    // ahead of it is meant for what is coming. On its way closed it
    // has what is drawn.
    pub(crate) fn reach(&self, now: Instant) -> f32 {
        self.form.reach(self.width, now)
    }

    // A rail opens while it is pointed at, stays open while its
    // search field has the keys, and else closes. True when that set
    // it off, or turned it round.
    pub fn aim(&mut self, pointed_at: bool, now: Instant) -> bool {
        let to = if pointed_at || self.has_keys() {
            End::Open
        } else {
            End::Closed
        };
        self.form.aim(to, self.animate, now)
    }

    // What the clock alone changed: true when a rail's next frame is
    // due, the last of them where it rests.
    pub fn tick(&mut self, now: Instant) -> bool {
        self.form.tick(now)
    }

    #[must_use]
    pub const fn next_frame(&self) -> Option<Instant> {
        self.form.next_frame()
    }

    // How wide it is in full, which is the settings file's to keep:
    // a rail or a hidden sidebar still has it.
    #[must_use]
    pub const fn width(&self) -> f32 {
        self.width
    }

    // While it has the keys, what is typed in it leaves out the rows it
    // is not found in (`found.rs`).
    #[must_use]
    pub const fn search(&self) -> &TextField {
        &self.search
    }

    pub fn toggle(&mut self) {
        self.turn_into(self.form.toggled());
    }

    // The settings were changed while Flux runs: it is as they say now,
    // whatever it was toggled or dragged to.
    pub fn set_form(&mut self, form: SidebarForm) {
        self.turn_into(Form::of(form));
    }

    pub const fn set_width(&mut self, width: f32) {
        self.width = width;
    }

    pub const fn set_animate(&mut self, animate: bool) {
        self.animate = animate;
    }

    pub fn toggle_rail(&mut self) {
        self.turn_into(self.form.rail_toggled());
    }

    // A field that cannot be seen takes no keys, and an edge that is
    // not there is not held: a hidden sidebar has neither, and a
    // closed rail.
    fn turn_into(&mut self, form: Form) {
        self.form = form;
        if form != Form::Full {
            self.search.blur();
            self.edge_held = false;
        }
    }

    // A left press. A row is a tab, by its number in the mux, until groups
    // have rows of their own. True when it changed what is shown.
    pub fn press(&mut self, hit: SidebarHit, mux: &mut Mux) -> bool {
        match hit {
            SidebarHit::Row(row) => {
                let left = self.leave_search();
                mux.select_tab(row) || left
            }
            SidebarHit::Search => self.search.focus(),
            SidebarHit::Edge => {
                self.edge_held = true;
                self.leave_search()
            }
            // What it does is whoever keeps the tabs' to say: the sidebar
            // gives up the keys, as for a press on any of its ground.
            SidebarHit::Close(_) | SidebarHit::Ground => self.leave_search(),
            // The field keeps the keys, to have them back as the menu closes:
            // were its words dropped, other rows would be under the menu.
            SidebarHit::More(_) => false,
        }
    }

    // While it does, no move of the pointer is anything else's: a
    // drag that crosses a row or a button stays the drag it began as.
    #[must_use]
    pub const fn holds_pointer(&self) -> bool {
        self.edge_held
    }

    // The pointer moved to `x` points from the sidebar's left while
    // the edge is held: the old Flux's drag, as wide as where the
    // pointer is, in whole points, between the narrowest and widest a
    // drag makes it. True when that changed its width.
    pub fn drag(&mut self, x: f32) -> bool {
        if !self.edge_held {
            return false;
        }
        let (least, most) = SIDEBAR_DRAG_WIDTHS;
        let width = x.round().max(least).min(most);
        let changed = (width - self.width).abs() > f32::EPSILON;
        self.width = width;
        changed
    }

    // The button was let go, or its release may never come (the
    // window lost the keyboard). True when the edge was held.
    pub const fn let_go(&mut self) -> bool {
        std::mem::replace(&mut self.edge_held, false)
    }

    // A press anywhere but on the field, or Escape in it: the keys
    // leave it, and what was typed stays. True when they were there.
    pub fn leave_search(&mut self) -> bool {
        self.search.blur()
    }

    // Whether typing is the sidebar's own: whoever sends keys their
    // way asks this and no field of the sidebar's, so a second
    // field that takes keys changes the sidebar and no router.
    #[must_use]
    pub const fn has_keys(&self) -> bool {
        self.search.focused()
    }

    // A key that is no chord of the keymap's. True when it changed
    // what is shown.
    pub fn key(&mut self, key: &KeyInput, modifiers: Modifiers) -> bool {
        match self.search.key(key, modifiers) {
            Answer::Edited | Answer::Moved => true,
            Answer::Escape => self.leave_search(),
            // Enter is `picks`'s, which is asked first.
            Answer::Enter | Answer::Nothing => false,
        }
    }

    // Enter while tabs are searched goes to the first found, and the keys
    // leave the field: the search is over. None where the key is no such
    // Enter, and is `key`'s. With no tab found it does nothing.
    pub fn picks(
        &mut self,
        key: &KeyInput,
        tabs: &mut Mux,
        frames: &dyn Frames,
        home: Option<&Path>,
    ) -> Option<bool> {
        let is_enter = key.press == Press::Pressed
            && !key.repeat
            && key.logical == Key::Named(NamedKey::Enter);
        if !is_enter || found::looked_for(self).is_empty() {
            return None;
        }
        let first = found::listed(self, tabs, frames, home)
            .first()
            .map(|(index, _)| *index);
        Some(first.is_some_and(|index| {
            let _was_another = tabs.select_tab(index);
            self.leave_search()
        }))
    }

    // What an input method sends goes where a key that types does:
    // to the search field. True when it changed what is shown.
    pub fn compose(&mut self, composing: &Composing) -> bool {
        self.search.compose(composing)
    }

    pub fn composed(&mut self, text: &str) -> bool {
        self.search.composed(text)
    }

    // What is pasted goes where typing does: into the search field,
    // while it has the keys.
    pub fn paste(&mut self, text: &str) -> bool {
        self.search.paste(text)
    }

    // What is done to a line being typed, whichever has the keys.
    pub fn undo(&mut self) -> bool {
        self.search.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.search.redo()
    }

    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        self.search.selected_text()
    }

    pub fn cut(&mut self) -> Option<String> {
        self.search.cut()
    }

    // Where the button that opens a tab's menu is, by the tab's number in
    // the mux, in the bounds the sidebar is drawn in.
    #[must_use]
    pub fn more_button(&self, bounds: Rect, context: Context<'_>, tab: usize) -> Option<Rect> {
        draw::more_button(self, bounds, context, tab)
    }

    // Where its search field's caret is, in the bounds the sidebar
    // is drawn in. None while the field has not the keys.
    #[must_use]
    pub fn caret_area(&self, bounds: Rect, context: Context<'_>) -> Option<Rect> {
        draw::uncovered_search(self, bounds)
            .and_then(|search| self.search.caret_area(search, context))
    }
}
