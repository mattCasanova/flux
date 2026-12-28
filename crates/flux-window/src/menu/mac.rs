use std::sync::Arc;

use flux_keys::menu::{Entry, MENUS, Role, SystemItem};
use flux_keys::{Action, Chord, Keymap};
use muda::accelerator::{Accelerator, AcceleratorParseError};
use muda::{AboutMetadata, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

use crate::MenuConfig;

// The system shows the menu for as long as this is kept.
pub(crate) struct MenuBar {
    _menu: Option<Menu>,
}

// The old Flux's: `flux-keys` says which action is in which menu,
// and this makes it the app's menu bar. Call on the main thread,
// once the loop runs. A line picked is handed to `picked`, by its
// action. With no menu bar Flux still runs: every key works, and
// the window's close button quits.
pub(crate) fn install<P>(config: &MenuConfig, picked: P) -> MenuBar
where
    P: Fn(Action) + Send + Sync + 'static,
{
    let menu = match build(config) {
        Ok(menu) => menu,
        Err(error) => {
            log::error!("no menu bar: {error}: {}", error.cause);
            return MenuBar { _menu: None };
        }
    };
    menu.init_for_nsapp();
    // muda keeps one handler for the whole process, as `log` keeps
    // one logger: this is the only place that sets it.
    drop(MenuEvent::set_event_handler(Some(Arc::new(
        move |event: MenuEvent| {
            if let Some(action) = action_of(event.id.as_ref()) {
                picked(action);
            }
        },
    ))));
    MenuBar { _menu: Some(menu) }
}

fn build(config: &MenuConfig) -> Result<Menu, MenuError> {
    let bar = Menu::new();
    for plan in &MENUS {
        let failed = |cause| MenuError {
            menu: plan.title,
            cause,
        };
        let menu = Submenu::new(plan.title, true);
        for entry in plan.entries {
            match entry {
                Entry::Separator => menu.append(&PredefinedMenuItem::separator()),
                Entry::System(item) => menu.append(&system_item(*item, config)),
                Entry::Action(action) => menu.append(&MenuItem::with_id(
                    action.name(),
                    action.label(),
                    true,
                    key_equivalent(&config.keymap, *action),
                )),
            }
            .map_err(failed)?;
        }
        bar.append(&menu).map_err(failed)?;
        match plan.role {
            Role::Window => menu.set_as_windows_menu_for_nsapp(),
            Role::Help => menu.set_as_help_menu_for_nsapp(),
            Role::App | Role::Plain => {}
        }
    }
    Ok(bar)
}

// A line's id is its action's name in the settings file.
fn action_of(id: &str) -> Option<Action> {
    let action = Action::from_name(id);
    if action.is_none() {
        log::error!("a menu line with no action was picked: {id:?}");
    }
    action
}

// The key shown beside a line, which the system also acts on. Only a
// chord with Cmd: a menu must never take a key that would otherwise
// be typed (Tab, Enter, PageUp).
fn key_equivalent(keymap: &Keymap, action: Action) -> Option<Accelerator> {
    let chord = keymap.chord_for(action)?;
    if !chord.modifiers.super_key {
        return None;
    }
    match accelerator(chord) {
        Ok(accelerator) => Some(accelerator),
        Err(error) => {
            log::warn!(
                "the menu cannot show {} for {}: {error}; the key itself still works",
                chord.to_config_string(),
                action.label()
            );
            None
        }
    }
}

// muda reads a chord as the settings file spells one.
fn accelerator(chord: Chord) -> Result<Accelerator, AcceleratorParseError> {
    chord.to_config_string().parse()
}

fn system_item(item: SystemItem, config: &MenuConfig) -> PredefinedMenuItem {
    let name = config.app_name;
    match item {
        SystemItem::About => PredefinedMenuItem::about(
            Some(&format!("About {name}")),
            Some(AboutMetadata {
                name: Some(name.to_owned()),
                version: Some(config.version.to_owned()),
                ..AboutMetadata::default()
            }),
        ),
        SystemItem::Services => PredefinedMenuItem::services(None),
        SystemItem::Hide => PredefinedMenuItem::hide(Some(&format!("Hide {name}"))),
        SystemItem::HideOthers => PredefinedMenuItem::hide_others(None),
        SystemItem::ShowAll => PredefinedMenuItem::show_all(None),
        SystemItem::Minimize => PredefinedMenuItem::minimize(None),
        SystemItem::Zoom => PredefinedMenuItem::zoom(None),
        SystemItem::Fullscreen => PredefinedMenuItem::fullscreen(None),
    }
}

#[derive(Debug, thiserror::Error)]
#[error("the {menu} menu could not be built")]
struct MenuError {
    menu: &'static str,
    #[source]
    cause: muda::Error,
}

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use flux_input::Modifiers;
    use flux_keys::{Action, Chord, KeySpec, Keymap};
    use flux_testlog::{at, logged};

    use super::{MenuError, accelerator, action_of, key_equivalent};

    // One that could not would lose its menu key without a word in
    // any other test.
    #[test]
    fn every_default_chord_with_cmd_can_be_a_menu_key() {
        let keymap = Keymap::defaults_for(true);
        for action in Action::ALL {
            let chord = keymap.chord_for(*action).expect("each has a default");
            if !chord.modifiers.super_key {
                assert!(
                    action.name().starts_with("scroll_"),
                    "{action:?} leads with Cmd"
                );
                assert!(key_equivalent(&keymap, *action).is_none(), "{action:?}");
                continue;
            }
            assert!(
                accelerator(chord).is_ok(),
                "{action:?}: {}",
                chord.to_config_string()
            );
        }
    }

    #[test]
    fn a_line_is_found_by_its_actions_name() {
        for action in Action::ALL {
            assert_eq!(action_of(action.name()), Some(*action));
        }
    }

    #[test]
    fn a_line_with_no_action_is_an_error_in_the_log_and_runs_nothing() {
        let (action, log) = logged(|| action_of("no_such_action"));
        assert_eq!(action, None);
        assert_eq!(
            at(&log, log::Level::Error),
            ["a menu line with no action was picked: \"no_such_action\""]
        );
    }

    #[test]
    fn a_chord_without_cmd_is_not_a_menu_key_so_the_menu_takes_no_typing() {
        let linux = Keymap::defaults_for(false);
        for action in Action::ALL {
            assert!(key_equivalent(&linux, *action).is_none(), "{action:?}");
        }
        let unbound = Keymap::new(&[]);
        assert!(key_equivalent(&unbound, Action::NewTab).is_none());
    }

    // muda splits a chord at each plus, so it cannot read the plus
    // key itself.
    #[test]
    fn a_chord_the_menu_cannot_show_is_a_warning_and_the_line_has_no_key() {
        let plus = Chord::parse("cmd++").expect("Flux reads it");
        let keymap = Keymap::new(&[(Action::NewTab, plus)]);
        let (key, log) = logged(|| key_equivalent(&keymap, Action::NewTab));
        assert!(key.is_none());
        let warnings = at(&log, log::Level::Warn);
        assert_eq!(warnings.len(), 1);
        assert!(
            warnings[0].starts_with("the menu cannot show cmd++ for New tab: "),
            "{warnings:?}"
        );
        assert!(warnings[0].ends_with("; the key itself still works"));
    }

    #[test]
    fn a_rebound_key_is_the_one_the_menu_shows() {
        let cmd = Modifiers {
            super_key: true,
            ..Modifiers::default()
        };
        let rebound = Keymap::new(&[(Action::NewTab, Chord::new(cmd, KeySpec::Char('n')))]);
        assert_eq!(
            key_equivalent(&rebound, Action::NewTab),
            accelerator(Chord::new(cmd, KeySpec::Char('n'))).ok()
        );
        assert_ne!(
            key_equivalent(&rebound, Action::NewTab),
            key_equivalent(&Keymap::defaults_for(true), Action::NewTab)
        );
    }

    #[test]
    fn a_menu_that_could_not_be_built_is_named_and_keeps_mudas_reason() {
        let cause = muda::Error::NotAChildOfThisMenu;
        let reason = cause.to_string();
        let error = MenuError {
            menu: "View",
            cause,
        };
        assert_eq!(error.to_string(), "the View menu could not be built");
        assert_eq!(error.source().map(ToString::to_string), Some(reason));
    }
}
