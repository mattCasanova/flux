use flux_drawlist::Icon;
use flux_input::{Composing, KeyInput, Modifiers};
use flux_math::Rect;
use flux_mux::Mux;

use crate::constants::{RAIL_WIDTH, SEARCH_PLACEHOLDER, SIDEBAR_DRAG_WIDTHS};
use crate::hit::{Hit, SidebarHit};
use crate::text_field::{Answer, TextField};
use crate::tooltip::Tooltip;
use crate::view::Context;

mod draw;

// What the sidebar is just now. As a rail it is only as wide as its
// icons: each tab's is where the full panel has it. One value, so
// what only a rail has is the rail's own (how far it is open over
// the panes will be), and no hidden sidebar is said to have it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarForm {
    // It comes back as what it was.
    Hidden { as_rail: bool },
    Rail,
    Full,
}

// The sidebar, one object: it holds which form it is in, how wide it
// is in full and its search field; it says what a press or a key on
// it does; and it draws itself (`draw.rs`), a head and then a row a
// tab. The tabs are the mux's: it reads them at each draw and keeps
// none. The engine's `State` owns one, and its router routes to it;
// nothing else reaches its fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Sidebar {
    form: SidebarForm,
    // The full panel's, in every form.
    width: f32,
    // Its edge is held: from a press on it until the button is let
    // go, every move of the pointer is the edge's.
    edge_held: bool,
    search: TextField,
}

impl Sidebar {
    #[must_use]
    pub const fn new(form: SidebarForm, width: f32) -> Self {
        Self {
            form,
            width,
            edge_held: false,
            search: TextField::new(
                Icon::Search,
                SEARCH_PLACEHOLDER,
                Hit::Sidebar(SidebarHit::Search),
            ),
        }
    }

    #[must_use]
    pub const fn shown(&self) -> bool {
        !matches!(self.form, SidebarForm::Hidden { .. })
    }

    // How much of the window's width it takes from the panes.
    #[must_use]
    pub const fn room(&self) -> f32 {
        match self.form {
            SidebarForm::Hidden { .. } => 0.0,
            SidebarForm::Rail => RAIL_WIDTH,
            SidebarForm::Full => self.width,
        }
    }

    // How wide it is in full, which is the settings file's to keep:
    // a rail or a hidden sidebar still has it.
    #[must_use]
    pub const fn width(&self) -> f32 {
        self.width
    }

    // What is typed in it leaves no row out yet: searching waits for
    // groups.
    #[must_use]
    pub const fn search(&self) -> &TextField {
        &self.search
    }

    pub fn toggle(&mut self) {
        self.turn_into(match self.form {
            SidebarForm::Hidden { as_rail: true } => SidebarForm::Rail,
            SidebarForm::Hidden { as_rail: false } => SidebarForm::Full,
            SidebarForm::Rail => SidebarForm::Hidden { as_rail: true },
            SidebarForm::Full => SidebarForm::Hidden { as_rail: false },
        });
    }

    // The old Flux's: from hidden it shows, as a rail, whatever it
    // was before.
    pub fn toggle_rail(&mut self) {
        self.turn_into(match self.form {
            SidebarForm::Rail => SidebarForm::Full,
            SidebarForm::Full | SidebarForm::Hidden { .. } => SidebarForm::Rail,
        });
    }

    // Only the full panel has a search field and an edge to drag: a
    // field that cannot be seen takes no keys, and an edge that is
    // not there is not held.
    fn turn_into(&mut self, form: SidebarForm) {
        self.form = form;
        if form != SidebarForm::Full {
            self.search.blur();
            self.edge_held = false;
        }
    }

    // A left press. A row is a tab, in the mux's order, until groups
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
            Answer::Edited => true,
            Answer::Escape => self.leave_search(),
            // Nothing is searched yet, so Enter has nothing to do.
            Answer::Enter | Answer::Nothing => false,
        }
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

    // Where its search field's caret is, in the bounds the sidebar
    // is drawn in. None while the field has not the keys.
    #[must_use]
    pub fn caret_area(&self, bounds: Rect, context: Context<'_>) -> Option<Rect> {
        draw::search_rect(self.form, bounds)
            .and_then(|search| self.search.caret_area(search, context))
    }

    pub(crate) fn tooltip(&self, bounds: Rect, context: Context<'_>) -> Option<Tooltip> {
        draw::tooltip(self.form, bounds, context)
    }
}
