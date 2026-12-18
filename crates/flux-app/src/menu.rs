//! The menu bar on macOS.
//!
//! The plan — which action is in which menu — lives in `flux-keys`.
//! `mac::install` turns that plan into the system's menu bar. A
//! menu item does what its key does: it hands the action to
//! `App::run_menu_action`.

#[cfg(any(target_os = "macos", test))]
pub(crate) use flux_keys::menu::{Entry, menus};

#[cfg(target_os = "macos")]
pub(crate) use flux_keys::menu::{Role, SystemItem, title};

#[cfg(test)]
pub(crate) use flux_keys::menu::listed_actions;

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
