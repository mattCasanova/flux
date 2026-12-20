use flux_config::Sidebar as SidebarSettings;
use flux_input::{KeyInput, Modifiers};
use flux_mux::Mux;
use flux_views::{Answer, SidebarHit, TextField, search_field};

// The sidebar's own state, and what a press or a key on it does.
// `State` owns one and routes to it; nothing else reaches its fields.
// The rail's slide and a drag of its edge will be held here too.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sidebar {
    shown: bool,
    width: f32,
    search: TextField,
}

impl Sidebar {
    pub(crate) const fn new(settings: SidebarSettings) -> Self {
        Self {
            shown: settings.shown,
            width: settings.width,
            search: search_field(),
        }
    }

    pub(crate) const fn shown(&self) -> bool {
        self.shown
    }

    pub(crate) const fn width(&self) -> f32 {
        self.width
    }

    pub(crate) const fn search(&self) -> &TextField {
        &self.search
    }

    // A field that cannot be seen takes no keys.
    pub(crate) const fn toggle(&mut self) {
        self.shown = !self.shown;
        if !self.shown {
            self.search.blur();
        }
    }

    // What each row says, top to bottom. A row is a tab, in the mux's
    // order, until groups have rows of their own: `press` reads a row
    // the same way. What is typed in the search field leaves none out
    // yet: searching waits for groups.
    pub(crate) fn rows(mux: &Mux, home: Option<&std::path::Path>) -> Vec<String> {
        mux.tabs().iter().map(|tab| tab.title(home)).collect()
    }

    // A left press. True when it changed what is shown.
    pub(crate) const fn press(&mut self, hit: SidebarHit, mux: &mut Mux) -> bool {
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
    pub(crate) const fn leave_search(&mut self) -> bool {
        self.search.blur()
    }

    // A key that is no chord of the keymap's. True when it changed
    // what is shown.
    pub(crate) fn key(&mut self, key: &KeyInput, modifiers: Modifiers) -> bool {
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
    use std::path::{Path, PathBuf};

    use flux_config::Config;
    use flux_input::{Key, KeyInput, Modifiers, NamedKey, Press};
    use flux_mux::Mux;
    use flux_views::SidebarHit;

    use super::Sidebar;

    const HOME: &str = "/Users/someone";
    const NONE: Modifiers = Modifiers {
        shift: false,
        control: false,
        alt: false,
        super_key: false,
    };

    fn sidebar() -> Sidebar {
        Sidebar::new(Config::default().sidebar)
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
    fn it_opens_as_the_settings_say_and_toggles_from_there() {
        let settings = Config::default().sidebar;
        let mut sidebar = Sidebar::new(settings);
        assert_eq!(sidebar.shown(), settings.shown);
        assert!((sidebar.width() - settings.width).abs() < f32::EPSILON);
        sidebar.toggle();
        assert_eq!(sidebar.shown(), !settings.shown);
        sidebar.toggle();
        assert_eq!(sidebar.shown(), settings.shown);
    }

    #[test]
    fn there_is_a_row_for_each_tab_called_by_its_title() {
        let mux = mux_with_tabs(3);
        assert_eq!(Sidebar::rows(&mux, Some(Path::new(HOME))), ["~", "~", "~"]);
        assert_eq!(Sidebar::rows(&mux, None), ["someone"; 3]);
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
