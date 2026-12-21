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

#[cfg(test)]
mod tests {
    use super::{Entry, MENUS, Role};
    use crate::Action;

    fn listed() -> Vec<Action> {
        MENUS
            .iter()
            .flat_map(|menu| menu.entries)
            .filter_map(|entry| match entry {
                Entry::Action(action) => Some(*action),
                Entry::System(_) | Entry::Separator => None,
            })
            .collect()
    }

    #[test]
    fn every_action_is_in_exactly_one_menu() {
        let listed = listed();
        for action in Action::ALL {
            let times = listed.iter().filter(|listed| *listed == action).count();
            assert_eq!(times, 1, "{action:?} is in {times} menus");
        }
        assert_eq!(listed.len(), Action::ALL.len());
    }

    #[test]
    fn no_menu_is_empty_or_starts_ends_or_doubles_a_line_between() {
        for menu in &MENUS {
            let entries = menu.entries;
            assert!(!entries.is_empty(), "{} is empty", menu.title);
            assert_ne!(entries.first(), Some(&Entry::Separator), "{}", menu.title);
            assert_ne!(entries.last(), Some(&Entry::Separator), "{}", menu.title);
            assert!(
                !entries
                    .windows(2)
                    .any(|pair| pair == [Entry::Separator, Entry::Separator]),
                "{} has two lines together",
                menu.title
            );
        }
    }

    #[test]
    fn the_app_menu_is_first_and_ends_in_flux_s_own_quit() {
        let roles: Vec<Role> = MENUS.iter().map(|menu| menu.role).collect();
        assert_eq!(roles.first(), Some(&Role::App));
        assert_eq!(roles.iter().filter(|role| **role == Role::App).count(), 1);
        assert_eq!(
            roles.iter().filter(|role| **role == Role::Window).count(),
            1
        );
        assert_eq!(
            MENUS[0].entries.last(),
            Some(&Entry::Action(Action::Quit)),
            "Quit ends the app menu"
        );
    }
}
