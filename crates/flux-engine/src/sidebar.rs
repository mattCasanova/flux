use flux_config::Sidebar as SidebarSettings;
use flux_mux::Mux;
use flux_views::SidebarHit;

// The sidebar's own state, and what a press on it does. `State` owns
// one and routes to it; nothing else reaches its fields. The rail's
// slide and a drag of its edge will be held here too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sidebar {
    shown: bool,
    width: f32,
}

impl Sidebar {
    pub(crate) const fn new(settings: SidebarSettings) -> Self {
        Self {
            shown: settings.shown,
            width: settings.width,
        }
    }

    pub(crate) const fn shown(self) -> bool {
        self.shown
    }

    pub(crate) const fn width(self) -> f32 {
        self.width
    }

    pub(crate) const fn toggle(&mut self) {
        self.shown = !self.shown;
    }

    // What each row says, top to bottom. A row is a tab, in the mux's
    // order, until groups have rows of their own: `press` reads a row
    // the same way.
    pub(crate) fn rows(mux: &Mux, home: Option<&std::path::Path>) -> Vec<String> {
        mux.tabs().iter().map(|tab| tab.title(home)).collect()
    }

    // A left press. True when it changed what is shown.
    pub(crate) const fn press(hit: SidebarHit, mux: &mut Mux) -> bool {
        match hit {
            SidebarHit::Row(row) => mux.select_tab(row),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use flux_config::Config;
    use flux_mux::Mux;
    use flux_views::SidebarHit;

    use super::Sidebar;

    const HOME: &str = "/Users/someone";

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
        assert!(Sidebar::press(SidebarHit::Row(0), &mut mux));
        assert_eq!(mux.current(), 0);
    }

    #[test]
    fn a_press_on_the_row_in_front_or_one_with_no_tab_changes_nothing() {
        let mut mux = mux_with_tabs(3);
        assert!(!Sidebar::press(SidebarHit::Row(2), &mut mux));
        assert!(!Sidebar::press(SidebarHit::Row(3), &mut mux));
        assert_eq!(mux.current(), 2);
    }
}
