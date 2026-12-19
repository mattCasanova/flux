mod constants;
mod crash;
mod engine;
mod logging;
mod paths;

use std::process::ExitCode;

use flux_window::WindowConfig;

use crate::constants::{APP_NAME, WINDOW_SIZE};
use crate::engine::Engine;

fn main() -> ExitCode {
    let _log = match logging::start() {
        Ok(handle) => handle,
        Err(error) => {
            logging::report_without_log(&error);
            return ExitCode::FAILURE;
        }
    };
    let config = WindowConfig {
        title: APP_NAME.to_owned(),
        size: WINDOW_SIZE,
    };
    match flux_window::run(config, Engine::start) {
        Ok(()) => {
            log::info!("Flux closed");
            ExitCode::SUCCESS
        }
        Err(error) => {
            log::error!("{}", logging::chain(&error));
            ExitCode::FAILURE
        }
    }
}
