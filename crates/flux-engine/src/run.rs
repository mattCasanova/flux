use std::error::Error;
use std::process::ExitCode;

use flux_config::Config;
use flux_keys::Keymap;
use flux_window::{MenuConfig, WindowConfig};

use crate::constants::{APP_NAME, FOLDER, LOG, ON_A_MAC, VERSION};
use crate::engine::{Engine, Settled};
use crate::{keyboard, settings, shell_choice};

pub fn run() -> ExitCode {
    let state = match flux_paths::state(FOLDER) {
        Ok(state) => state,
        Err(error) => {
            tell_terminal(&error);
            return ExitCode::FAILURE;
        }
    };
    let _log = match flux_log::start(LOG, &state) {
        Ok(log) => log,
        Err(error) => {
            tell_terminal(&error);
            return ExitCode::FAILURE;
        }
    };
    // Before the window opens: its title and size are settings.
    let folder = flux_paths::config(FOLDER);
    let config = settings::read_config(folder.as_deref());
    // Made once: the menu bar shows the keys the state runs.
    let keymap = settings::keymap(&config.keys);
    // Chosen once: every pane starts the same shell.
    let shell = shell_choice::from_environment();
    let home = std::env::home_dir();
    if home.is_none() {
        log::warn!("no home folder (HOME is not set): the first tab is called \"shell\"");
    }
    // `[terminal] option_as_alt` is told twice: to the window
    // (`window_config`), which has the system leave out what an
    // Option that is Alt would type, and, in the keyboard, to
    // whoever turns a key into bytes, which then sends Alt for it.
    let keyboard = keyboard::of(ON_A_MAC, config.terminal.option_as_alt);
    log::info!("keys typed to a shell are read as {keyboard:?}");
    let window = window_config(&config, keymap.clone());
    match flux_window::run(window, move |window, waker| {
        let settled = Settled {
            config: &config,
            keymap,
            keyboard,
            folder: folder.as_deref().ok(),
            home,
            shell,
        };
        Engine::start(window, waker, settled)
    }) {
        Ok(()) => {
            log::info!("{APP_NAME} closed");
            ExitCode::SUCCESS
        }
        Err(error) => {
            log::error!("{}", flux_log::chain(&error));
            ExitCode::FAILURE
        }
    }
}

fn window_config(config: &Config, keymap: Keymap) -> WindowConfig {
    WindowConfig {
        title: config.window.title.clone(),
        size: config.window.size,
        option_as_alt: keyboard::option_as_alt(config.terminal.option_as_alt),
        menu: MenuConfig {
            app_name: APP_NAME,
            version: VERSION,
            keymap,
        },
    }
}

#[expect(
    clippy::print_stderr,
    reason = "the log did not start, so the terminal is the only place left to say why"
)]
fn tell_terminal(error: &(dyn Error + 'static)) {
    eprintln!("{APP_NAME} could not start: {}", flux_log::chain(error));
}

#[cfg(test)]
mod tests {
    use flux_config::{Config, Terminal};
    use flux_keys::{Keymap, OptionAsAlt};

    use super::window_config;

    #[test]
    fn the_window_is_told_the_settings_title_size_and_which_option_keys_are_alt() {
        for (setting, told) in [
            (flux_config::OptionAsAlt::Neither, OptionAsAlt::Neither),
            (flux_config::OptionAsAlt::Left, OptionAsAlt::Left),
            (flux_config::OptionAsAlt::Right, OptionAsAlt::Right),
            (flux_config::OptionAsAlt::Both, OptionAsAlt::Both),
        ] {
            let config = Config {
                terminal: Terminal {
                    option_as_alt: setting,
                },
                ..Config::default()
            };
            let window = window_config(&config, Keymap::defaults());
            assert_eq!(window.option_as_alt, told, "{setting:?}");
            assert_eq!(window.title, config.window.title);
            assert_eq!(window.size, config.window.size);
            assert_eq!(window.menu.keymap, Keymap::defaults());
        }
    }
}
