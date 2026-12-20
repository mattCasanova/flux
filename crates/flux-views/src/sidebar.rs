use flux_drawlist::Icon;
use flux_input::{KeyInput, Modifiers};
use flux_mux::Mux;

use crate::constants::{SEARCH_PLACEHOLDER, SIDEBAR_DRAG_WIDTHS};
use crate::hit::{Hit, SidebarHit};
use crate::text_field::{Answer, TextField};

mod draw;

pub(crate) use draw::tooltip;

// The sidebar, one object: it holds whether it shows, how wide it is
// and its search field; it says what a press or a key on it does; and
// it draws itself (`draw.rs`), a head and then a row a tab. The tabs
// are the mux's: it reads them at each draw and keeps none. `State`
// owns one and routes to it; nothing else reaches its fields. The
// rail's slide will be held here too.
#[derive(Clone, Debug, PartialEq)]
pub struct Sidebar {
    shown: bool,
    width: f32,
    // Its edge is held: from a press on it until the button is let
    // go, every move of the pointer is the edge's.
    edge_held: bool,
    search: TextField,
}

impl Sidebar {
    #[must_use]
    pub const fn new(shown: bool, width: f32) -> Self {
        Self {
            shown,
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
        self.shown
    }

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

    // A field that cannot be seen takes no keys, and an edge that
    // cannot be seen is not held.
    pub const fn toggle(&mut self) {
        self.shown = !self.shown;
        if !self.shown {
            self.search.blur();
            self.edge_held = false;
        }
    }

    // A left press. A row is a tab, in the mux's order, until groups
    // have rows of their own. True when it changed what is shown.
    pub const fn press(&mut self, hit: SidebarHit, mux: &mut Mux) -> bool {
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
    pub const fn leave_search(&mut self) -> bool {
        self.search.blur()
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
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press};
    use flux_mux::Mux;

    use super::Sidebar;
    use crate::hit::SidebarHit;

    const HOME: &str = "/Users/someone";
    const NONE: Modifiers = Modifiers {
        shift: false,
        control: false,
        alt: false,
        super_key: false,
    };

    const fn sidebar() -> Sidebar {
        Sidebar::new(true, 230.0)
    }

    // With the keys in its search field, and `text` typed there.
    fn searching(text: &str) -> Sidebar {
        let mut sidebar = sidebar();
        assert!(sidebar.search.focus());
        sidebar.search.insert(text);
        sidebar
    }

    fn typed(text: &str) -> KeyInput {
        KeyInput {
            logical: Key::Character(text.to_owned()),
            unmodified: Key::Character(text.to_owned()),
            text: Some(text.to_owned()),
            press: Press::Pressed,
            repeat: false,
        }
    }

    fn named(key: NamedKey) -> KeyInput {
        KeyInput {
            logical: Key::Named(key),
            unmodified: Key::Named(key),
            text: None,
            press: Press::Pressed,
            repeat: false,
        }
    }

    fn mux_with_tabs(count: usize) -> Mux {
        let mut mux = Mux::new(Some(PathBuf::from(HOME)));
        for _ in 1..count {
            mux.new_tab().unwrap_or_else(|error| panic!("{error}"));
        }
        mux
    }

    #[test]
    fn it_opens_as_it_is_made_and_toggles_from_there() {
        for shown in [true, false] {
            let mut sidebar = Sidebar::new(shown, 269.0);
            assert_eq!(sidebar.shown(), shown);
            assert!((sidebar.width() - 269.0).abs() < f32::EPSILON);
            sidebar.toggle();
            assert_eq!(sidebar.shown(), !shown);
            sidebar.toggle();
            assert_eq!(sidebar.shown(), shown);
        }
    }

    #[test]
    fn a_new_sidebar_s_search_field_is_empty_and_without_the_keys() {
        assert_eq!(sidebar().search().text(), "");
        assert!(!sidebar().search().focused());
    }

    #[test]
    fn a_press_on_a_row_brings_its_tab_in_front() {
        let mut mux = mux_with_tabs(3);
        assert!(sidebar().press(SidebarHit::Row(0), &mut mux));
        assert_eq!(mux.current(), 0);
    }

    #[test]
    fn a_press_on_the_row_in_front_or_one_with_no_tab_changes_nothing() {
        let mut mux = mux_with_tabs(3);
        assert!(!sidebar().press(SidebarHit::Row(2), &mut mux));
        assert!(!sidebar().press(SidebarHit::Row(3), &mut mux));
        assert_eq!(mux.current(), 2);
    }

    #[test]
    fn the_keys_go_to_the_search_field_only_after_a_press_on_it() {
        let mut mux = mux_with_tabs(1);
        let mut sidebar = sidebar();
        assert!(!sidebar.search().focused());
        assert!(!sidebar.key(&typed("a"), NONE), "typing goes nowhere yet");
        assert_eq!(sidebar.search().text(), "");
        assert!(sidebar.press(SidebarHit::Search, &mut mux));
        assert!(sidebar.search().focused());
        assert!(sidebar.key(&typed("a"), NONE));
        assert_eq!(sidebar.search().text(), "a");
    }

    #[test]
    fn a_second_press_on_the_search_field_changes_nothing() {
        let mut mux = mux_with_tabs(1);
        let mut sidebar = searching("ab");
        assert!(!sidebar.press(SidebarHit::Search, &mut mux));
        assert!(sidebar.search().focused());
        assert_eq!(sidebar.search().text(), "ab");
    }

    #[test]
    fn escape_takes_the_keys_from_the_field_and_keeps_what_was_typed() {
        let mut sidebar = searching("ab");
        assert!(sidebar.key(&named(NamedKey::Escape), NONE));
        assert!(!sidebar.search().focused());
        assert_eq!(sidebar.search().text(), "ab");
        assert!(!sidebar.key(&typed("c"), NONE));
        assert_eq!(sidebar.search().text(), "ab");
    }

    #[test]
    fn a_press_on_a_row_takes_the_keys_from_the_field_even_on_the_row_in_front() {
        let mut mux = mux_with_tabs(2);
        let mut sidebar = searching("ab");
        assert!(
            sidebar.press(SidebarHit::Row(1), &mut mux),
            "the caret goes"
        );
        assert!(!sidebar.search().focused());
        assert_eq!(mux.current(), 1);
    }

    #[test]
    fn leaving_the_search_says_whether_the_keys_were_there() {
        let mut sidebar = searching("");
        assert!(sidebar.leave_search());
        assert!(!sidebar.leave_search());
    }

    #[test]
    fn hiding_the_sidebar_takes_the_keys_from_the_field_for_good() {
        let mut sidebar = searching("ab");
        sidebar.toggle();
        assert!(!sidebar.search().focused());
        sidebar.toggle();
        assert!(
            !sidebar.search().focused(),
            "shown again, it waits for a press"
        );
        assert_eq!(sidebar.search().text(), "ab");
    }

    #[test]
    fn enter_and_keys_that_type_nothing_change_nothing_while_searching() {
        let mut sidebar = searching("ab");
        for key in [NamedKey::Enter, NamedKey::ArrowUp, NamedKey::Shift] {
            assert!(!sidebar.key(&named(key), NONE), "{key:?}");
        }
        assert!(sidebar.search().focused());
        assert_eq!(sidebar.search().text(), "ab");
    }

    #[test]
    fn the_edit_keys_edit_the_field_while_searching() {
        let mut sidebar = searching("abc");
        assert!(sidebar.key(&named(NamedKey::ArrowLeft), NONE));
        assert!(sidebar.key(&named(NamedKey::Backspace), NONE));
        assert_eq!(sidebar.search().text(), "ac");
    }

    fn held() -> Sidebar {
        let mut sidebar = sidebar();
        let mut mux = mux_with_tabs(1);
        assert!(!sidebar.press(SidebarHit::Edge, &mut mux), "nothing drawn");
        sidebar
    }

    #[test]
    fn a_press_on_the_edge_takes_hold_of_it_until_it_is_let_go() {
        let mut sidebar = sidebar();
        assert!(!sidebar.holds_pointer());
        let mut held = held();
        assert!(held.holds_pointer());
        assert!(held.let_go());
        assert!(!held.holds_pointer());
        assert!(!held.let_go(), "it was not held");
        assert!(!sidebar.let_go());
    }

    #[test]
    fn held_the_sidebar_is_as_wide_as_where_the_pointer_is_in_whole_points() {
        let mut sidebar = held();
        assert!(sidebar.drag(300.4));
        assert!((sidebar.width() - 300.0).abs() < f32::EPSILON);
        assert!(!sidebar.drag(299.6), "the same whole point");
        assert!(sidebar.drag(299.4));
        assert!((sidebar.width() - 299.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_drag_stops_at_the_old_flux_s_narrowest_and_widest() {
        let mut sidebar = held();
        assert!(sidebar.drag(-50.0));
        assert!((sidebar.width() - 120.0).abs() < f32::EPSILON);
        assert!(!sidebar.drag(119.0), "still the narrowest");
        assert!(sidebar.drag(5000.0));
        assert!((sidebar.width() - 480.0).abs() < f32::EPSILON);
        assert!(!sidebar.drag(481.0), "still the widest");
    }

    // The settings file may say a width no drag would: it stands
    // until the edge is dragged.
    #[test]
    fn a_width_past_what_a_drag_makes_stands_until_the_edge_is_dragged() {
        let mut mux = mux_with_tabs(1);
        let mut wide = Sidebar::new(true, 900.0);
        assert!(!wide.press(SidebarHit::Edge, &mut mux));
        assert!((wide.width() - 900.0).abs() < f32::EPSILON);
        assert!(wide.drag(899.0));
        assert!((wide.width() - 480.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_move_of_the_pointer_changes_nothing_unless_the_edge_is_held() {
        let mut never_held = sidebar();
        assert!(!never_held.drag(300.0));
        let mut let_go = held();
        assert!(let_go.let_go());
        assert!(!let_go.drag(300.0));
        for free in [never_held, let_go] {
            assert!((free.width() - 230.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn a_press_on_the_edge_takes_the_keys_from_the_search_field() {
        let mut mux = mux_with_tabs(1);
        let mut sidebar = searching("ab");
        assert!(sidebar.press(SidebarHit::Edge, &mut mux), "the caret goes");
        assert!(!sidebar.search().focused());
        assert!(sidebar.holds_pointer());
    }

    #[test]
    fn hiding_the_sidebar_lets_go_of_its_edge() {
        let mut sidebar = held();
        sidebar.toggle();
        assert!(!sidebar.holds_pointer());
        sidebar.toggle();
        assert!(
            !sidebar.holds_pointer(),
            "shown again, it waits for a press"
        );
    }
}
