use crate::Action;
pub use crate::constants::MENUS;

// A line the system provides and acts on by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemItem {
    About,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Minimize,
    Zoom,
    Fullscreen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Action(Action),
    System(SystemItem),
    Separator,
}

// What the system should know a menu as, beyond its title: it names
// the first menu after the app, and adds the list of windows to the
// window menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    App,
    Plain,
    Window,
    Help,
}

// Which action is in which menu: plain data, the same on every
// system, so it is tested with no menu bar. Whoever has a menu bar
// (the window, on a Mac) builds it from this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Menu {
    pub title: &'static str,
    pub role: Role,
    pub entries: &'static [Entry],
}
