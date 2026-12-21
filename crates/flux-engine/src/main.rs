mod constants;
mod engine;
#[cfg(test)]
mod fakes;
mod menu_link;
mod parts;
mod saved;
mod settings;
mod state;

use std::error::Error;
use std::process::ExitCode;

use flux_window::{MenuConfig, WindowConfig};

use crate::constants::{APP_NAME, FOLDER, LOG, VERSION};
use crate::engine::Engine;
use crate::saved::Saved;

fn main() -> ExitCode {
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
    let themes = settings::themes(folder.as_deref().ok());
    let saved = Saved::new(settings::file_to_save_in(folder.as_deref().ok()), &config);
    // Made once: the menu bar shows the keys the state runs.
    let keymap = settings::keymap(&config.keys);
    let window = WindowConfig {
        title: config.window.title.clone(),
        size: config.window.size,
        menu: MenuConfig {
            app_name: APP_NAME,
            version: VERSION,
            keymap: keymap.clone(),
        },
    };
    match flux_window::run(window, move |window| {
        Engine::start(window, &config, keymap, &themes, saved)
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

#[cfg(test)]
mod tests {
    use flux_renderer::RenderError;
    use flux_window::RunError;

    #[test]
    fn a_failure_to_start_reads_each_cause_once() {
        let failure = RunError::Start(Box::new(RenderError::Device("out of memory".into())));
        assert_eq!(
            flux_log::chain(&failure),
            "the engine would not start: the GPU would not open: out of memory"
        );
    }
}
