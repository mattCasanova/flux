//! The menu bar: every action, grouped the way a Mac app groups them.
//!
//! The keymap, the command palette and the shortcut sheet all read
//! the action table in `keys.rs`; so does this. [`menus`] is the plan
//! — plain data, the same on every platform, and tested: each action
//! appears in exactly one menu. On macOS, `mac::install` turns it
//! into the system's menu bar. A menu item does what its key does: it
//! hands the action to `App::run_menu_action`.

use crate::keys::Action;

/// Items the system provides and handles by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SystemItem {
    About,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Minimize,
    Zoom,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Entry {
    Action(Action),
    System(SystemItem),
    Separator,
}

/// What the system should know a menu as, beyond its title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// The first menu, titled with the app's name by the system.
    App,
    Plain,
    /// The system adds the list of windows.
    Window,
    /// The system adds a search field over every menu item.
    Help,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MenuSpec {
    pub title: &'static str,
    pub role: Role,
    pub entries: Vec<Entry>,
}

/// The whole menu bar, left to right.
pub(crate) fn menus() -> Vec<MenuSpec> {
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

/// An action's wording in a menu: its label, with the mark Mac menus
/// give an item that opens something to choose from.
pub(crate) fn title(action: Action) -> String {
    let label = action.info().label;
    match action {
        Action::PickTheme | Action::CommandPalette | Action::Find | Action::OpenSettings => {
            format!("{label}…")
        }
        _ => label.to_string(),
    }
}

#[cfg(target_os = "macos")]
pub(crate) mod mac {
    //! The plan made real with `muda`, `AppKit`'s menus behind it.

    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, channel};

    use anyhow::Context;
    use muda::accelerator::Accelerator;
    use muda::{AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

    use super::{Entry, Role, SystemItem, menus, title};
    use crate::keys::{Action, Chord, Keymap};

    /// The installed menu bar. The system shows it for as long as
    /// this is kept.
    pub(crate) struct MenuBar {
        _menu: Menu,
    }

    /// Build the menu bar and make it the app's. Call once, on the
    /// main thread, after the event loop has started.
    ///
    /// A picked item's action comes out of the returned receiver;
    /// `wake` is called after each one so the event loop looks.
    pub(crate) fn install(
        keymap: &Keymap,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> anyhow::Result<(MenuBar, Receiver<Action>)> {
        let menu = Menu::new();
        for spec in menus() {
            let submenu = Submenu::new(spec.title, true);
            for entry in &spec.entries {
                match entry {
                    Entry::Separator => submenu.append(&PredefinedMenuItem::separator()),
                    Entry::System(item) => submenu.append(&system_item(*item)),
                    Entry::Action(action) => submenu.append(&MenuItem::with_id(
                        action.name(),
                        title(*action),
                        true,
                        key_equivalent(keymap, *action),
                    )),
                }
                .with_context(|| format!("adding {entry:?} to the {} menu", spec.title))?;
            }
            menu.append(&submenu)
                .with_context(|| format!("adding the {} menu", spec.title))?;
            match spec.role {
                Role::Window => submenu.set_as_windows_menu_for_nsapp(),
                Role::Help => submenu.set_as_help_menu_for_nsapp(),
                Role::App | Role::Plain => {}
            }
        }
        menu.init_for_nsapp();

        let (send, receive) = channel();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let Some(action) = Action::from_name(event.id.as_ref()) else {
                log::error!("a menu item with no action was picked: {:?}", event.id);
                return;
            };
            match send.send(action) {
                Ok(()) => wake(),
                // The receiver is gone only when the app is: nobody
                // is left to act.
                Err(_) => log::debug!("menu action {action:?} dropped: the app is closing"),
            }
        })));
        Ok((MenuBar { _menu: menu }, receive))
    }

    /// The key shown beside a menu item, which the system also acts
    /// on. Only chords with Cmd: a menu must never take a key that
    /// would otherwise be typed (Tab, Enter, `PageUp`).
    fn key_equivalent(keymap: &Keymap, action: Action) -> Option<Accelerator> {
        let chord = keymap.chord_for(action)?;
        if !chord.cmd {
            return None;
        }
        match accelerator(chord) {
            Ok(accelerator) => Some(accelerator),
            Err(e) => {
                log::warn!(
                    "the menu cannot show {} for {}: {e}; the key itself still works",
                    chord.to_config_string(),
                    action.info().label
                );
                None
            }
        }
    }

    fn accelerator(chord: &Chord) -> Result<Accelerator, muda::accelerator::AcceleratorParseError> {
        chord.to_config_string().parse()
    }

    /// Every chord Flux ships with Cmd in it can be shown in a menu.
    /// One that could not would lose its menu key without a word in
    /// any test.
    #[test]
    fn every_default_cmd_chord_can_be_a_menu_key() {
        let keymap = Keymap::defaults_for(true);
        for action in Action::ALL {
            if let Some(chord) = keymap.chord_for(*action).filter(|chord| chord.cmd)
                && let Err(e) = accelerator(chord)
            {
                panic!("{action:?} ({}): {e}", chord.to_config_string());
            }
        }
    }

    fn system_item(item: SystemItem) -> PredefinedMenuItem {
        match item {
            SystemItem::About => PredefinedMenuItem::about(
                Some("About Flux"),
                Some(AboutMetadata {
                    name: Some("Flux".into()),
                    version: Some(env!("CARGO_PKG_VERSION").into()),
                    ..AboutMetadata::default()
                }),
            ),
            SystemItem::Services => PredefinedMenuItem::services(None),
            SystemItem::Hide => PredefinedMenuItem::hide(Some("Hide Flux")),
            SystemItem::HideOthers => PredefinedMenuItem::hide_others(None),
            SystemItem::ShowAll => PredefinedMenuItem::show_all(None),
            SystemItem::Minimize => PredefinedMenuItem::minimize(None),
            SystemItem::Zoom => PredefinedMenuItem::zoom(None),
            SystemItem::Fullscreen => PredefinedMenuItem::fullscreen(None),
        }
    }
}

/// Every action in the menus, menu by menu, top to bottom.
#[cfg(test)]
pub(crate) fn listed_actions() -> Vec<Action> {
    menus()
        .iter()
        .flat_map(|menu| menu.entries.clone())
        .filter_map(|entry| match entry {
            Entry::Action(action) => Some(action),
            _ => None,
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
