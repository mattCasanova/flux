//! Which action is in which menu.
//!
//! Plain data, the same on every platform, and tested: each action
//! appears in exactly one menu. The system menu bar stays in the app.
//! A menu item does what its key does.

use crate::Action;

/// An item the system provides and handles by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemItem {
    /// About this app.
    About,
    /// The system's services menu.
    Services,
    /// Hide this app.
    Hide,
    /// Hide every other app.
    HideOthers,
    /// Show every app.
    ShowAll,
    /// Minimize the window.
    Minimize,
    /// Zoom the window.
    Zoom,
    /// Fill the screen.
    Fullscreen,
}

/// One line of a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// An action Flux runs.
    Action(Action),
    /// An item the system handles.
    System(SystemItem),
    /// A line between items.
    Separator,
}

/// What the system should know a menu as, beyond its title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The first menu, titled with the app's name by the system.
    App,
    /// An ordinary menu.
    Plain,
    /// The system adds the list of windows.
    Window,
    /// The system adds a search field over every menu item.
    Help,
}

/// One menu in the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuSpec {
    /// The title shown in the bar.
    pub title: &'static str,
    /// What the system should know this menu as.
    pub role: Role,
    /// The lines, top to bottom.
    pub entries: Vec<Entry>,
}

/// The whole menu bar, left to right.
#[must_use]
pub fn menus() -> Vec<MenuSpec> {
    vec![
        app_menu(),
        shell_menu(),
        edit_menu(),
        view_menu(),
        go_menu(),
        window_menu(),
        help_menu(),
    ]
}

/// The application menu: about, settings, the system's own items,
/// and Quit.
fn app_menu() -> MenuSpec {
    use Entry::{Action as Do, Separator as Sep, System as Sys};
    MenuSpec {
        title: "Flux",
        role: Role::App,
        entries: vec![
            Sys(SystemItem::About),
            Sep,
            Do(Action::OpenSettings),
            Do(Action::OpenConfig),
            Do(Action::PickTheme),
            Sep,
            Sys(SystemItem::Services),
            Sep,
            Sys(SystemItem::Hide),
            Sys(SystemItem::HideOthers),
            Sys(SystemItem::ShowAll),
            Sep,
            // Flux's own, not the system's: the system's ends the
            // app without asking, whatever is running in it.
            Do(Action::Quit),
        ],
    }
}

/// The Shell menu: opening and closing tabs, groups and panes, naming
/// a tab or a group, and moving a tab up and down the list.
fn shell_menu() -> MenuSpec {
    use Entry::{Action as Do, Separator as Sep};
    MenuSpec {
        title: "Shell",
        role: Role::Plain,
        entries: vec![
            Do(Action::NewTab),
            Do(Action::NewGroup),
            Do(Action::SplitRight),
            Do(Action::SplitDown),
            Sep,
            Do(Action::RenameTab),
            Do(Action::RenameGroup),
            Sep,
            Do(Action::MoveTabUp),
            Do(Action::MoveTabDown),
            Sep,
            Do(Action::ClosePane),
            Do(Action::CloseTab),
        ],
    }
}

/// The Edit menu.
fn edit_menu() -> MenuSpec {
    use Entry::{Action as Do, Separator as Sep};
    MenuSpec {
        title: "Edit",
        role: Role::Plain,
        entries: vec![
            Do(Action::Undo),
            Do(Action::Redo),
            Sep,
            Do(Action::Copy),
            Do(Action::Paste),
            Do(Action::CopyBlockOutput),
            Do(Action::RerunBlock),
            Sep,
            Do(Action::Find),
            Sep,
            Do(Action::ClearPane),
        ],
    }
}

/// The View menu: what is shown, and how large.
fn view_menu() -> MenuSpec {
    use Entry::{Action as Do, Separator as Sep, System as Sys};
    MenuSpec {
        title: "View",
        role: Role::Plain,
        entries: vec![
            Do(Action::CommandPalette),
            Sep,
            Do(Action::ToggleSidebar),
            Do(Action::SidebarRail),
            Do(Action::ZoomPane),
            Do(Action::ShowChanges),
            Sep,
            Do(Action::FontBigger),
            Do(Action::FontSmaller),
            Do(Action::FontReset),
            Sep,
            Do(Action::ScrollLineUp),
            Do(Action::ScrollLineDown),
            Do(Action::ScrollPageUp),
            Do(Action::ScrollPageDown),
            Sep,
            Sys(SystemItem::Fullscreen),
        ],
    }
}

/// The Go menu: from tab to tab, group to group, pane to pane, block
/// to block.
fn go_menu() -> MenuSpec {
    use Entry::{Action as Do, Separator as Sep};
    let groups = Action::GROUPS.iter().map(|group| Do(*group));
    MenuSpec {
        title: "Go",
        role: Role::Plain,
        entries: [
            Do(Action::NextTab),
            Do(Action::PrevTab),
            Sep,
            Do(Action::NextGroup),
            Do(Action::PrevGroup),
            Sep,
        ]
        .into_iter()
        .chain(groups)
        .chain([
            Sep,
            Do(Action::FocusPaneLeft),
            Do(Action::FocusPaneRight),
            Do(Action::FocusPaneUp),
            Do(Action::FocusPaneDown),
            Sep,
            Do(Action::PrevBlock),
            Do(Action::NextBlock),
        ])
        .collect(),
    }
}

/// The Window menu, which the system adds its own items to.
fn window_menu() -> MenuSpec {
    use Entry::System as Sys;
    MenuSpec {
        title: "Window",
        role: Role::Window,
        entries: vec![Sys(SystemItem::Minimize), Sys(SystemItem::Zoom)],
    }
}

/// The Help menu.
fn help_menu() -> MenuSpec {
    use Entry::Action as Do;
    MenuSpec {
        title: "Help",
        role: Role::Help,
        entries: vec![Do(Action::ShowShortcuts)],
    }
}

/// An action's wording in a menu.
///
/// The four items that open a chooser gain the mark Mac menus use.
/// Every other action is shown by its plain label.
#[must_use]
pub fn title(action: Action) -> String {
    match action {
        Action::PickTheme | Action::CommandPalette | Action::Find | Action::OpenSettings => {
            format!("{}…", action.info().label)
        }
        other => other.info().label.to_string(),
    }
}

/// Every action in the menus, menu by menu, top to bottom.
#[must_use]
pub fn listed_actions() -> Vec<Action> {
    menus()
        .iter()
        .flat_map(|menu| menu.entries.iter().copied())
        .filter_map(|entry| match entry {
            Entry::Action(action) => Some(action),
            Entry::System(_) | Entry::Separator => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new action that nobody adds to a menu fails here, and so
    /// does one listed twice.
    #[test]
    fn every_action_is_in_exactly_one_menu() {
        let listed = listed_actions();
        for action in Action::ALL {
            let times = listed.iter().filter(|listed| *listed == action).count();
            assert_eq!(times, 1, "{action:?} is in {times} menus");
        }
        assert_eq!(listed.len(), Action::ALL.len());
    }

    #[test]
    fn menus_are_tidy() {
        let menus = menus();
        assert_eq!(menus[0].role, Role::App, "the app menu comes first");
        for menu in &menus {
            let entries = &menu.entries;
            assert!(!entries.is_empty(), "{} is empty", menu.title);
            assert_ne!(
                entries[0],
                Entry::Separator,
                "{} starts with a line",
                menu.title
            );
            assert_ne!(
                entries[entries.len() - 1],
                Entry::Separator,
                "{} ends with a line",
                menu.title
            );
            assert!(
                !entries
                    .windows(2)
                    .any(|pair| pair == [Entry::Separator, Entry::Separator]),
                "{} has two lines together",
                menu.title
            );
        }
        let quit = Entry::Action(Action::Quit);
        assert_eq!(
            menus[0].entries.last(),
            Some(&quit),
            "Quit ends the app menu"
        );
        for role in [Role::Window, Role::Help] {
            assert_eq!(menus.iter().filter(|menu| menu.role == role).count(), 1);
        }
    }

    #[test]
    fn items_that_open_a_chooser_say_so() {
        assert_eq!(title(Action::PickTheme), "Change theme…");
        assert_eq!(title(Action::NewTab), "New tab");
    }
}
