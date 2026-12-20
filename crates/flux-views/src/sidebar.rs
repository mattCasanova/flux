use flux_drawlist::Icon;
use flux_input::{KeyInput, Modifiers};
use flux_mux::Mux;

use crate::constants::SEARCH_PLACEHOLDER;
use crate::hit::{Hit, SidebarHit};
use crate::text_field::{Answer, TextField};

mod draw;

pub(crate) use draw::tooltip;

// The sidebar, one object: it holds whether it shows, how wide it is
// and its search field; it says what a press or a key on it does; and
// it draws itself (`draw.rs`), a head and then a row a tab. The tabs
// are the mux's: it reads them at each draw and keeps none. `State`
// owns one and routes to it; nothing else reaches its fields. The
// rail's slide and a drag of its edge will be held here too.
#[derive(Clone, Debug, PartialEq)]
pub struct Sidebar {
    shown: bool,
    width: f32,
    search: TextField,
}

impl Sidebar {
    #[must_use]
    pub const fn new(shown: bool, width: f32) -> Self {
        Self {
            shown,
            width,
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

    // A field that cannot be seen takes no keys.
    pub const fn toggle(&mut self) {
        self.shown = !self.shown;
        if !self.shown {
            self.search.blur();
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
        }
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
}
