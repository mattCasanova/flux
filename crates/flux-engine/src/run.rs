use std::error::Error;
use std::process::ExitCode;

use flux_window::{MenuConfig, WindowConfig};

use crate::constants::{APP_NAME, FOLDER, LOG, VERSION};
use crate::engine::{Engine, Settled};
use crate::{settings, shell_choice};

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
    let window = WindowConfig {
        title: config.window.title.clone(),
        size: config.window.size,
        menu: MenuConfig {
            app_name: APP_NAME,
            version: VERSION,
            keymap: keymap.clone(),
        },
    };
    match flux_window::run(window, move |window, waker| {
        let settled = Settled {
            config: &config,
            keymap,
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

#[expect(
    clippy::print_stderr,
    reason = "the log did not start, so the terminal is the only place left to say why"
)]
fn tell_terminal(error: &(dyn Error + 'static)) {
    eprintln!("{APP_NAME} could not start: {}", flux_log::chain(error));
}
