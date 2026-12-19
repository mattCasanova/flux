mod constants;
mod engine;

use flux_window::WindowConfig;

use crate::constants::{APP_NAME, DEFAULT_LOG_LEVEL, WINDOW_SIZE};
use crate::engine::Engine;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Dropping the handle stops the logging, so it lives until `main` returns.
    let _logger = flexi_logger::Logger::try_with_env_or_str(DEFAULT_LOG_LEVEL)?.start()?;
    let config = WindowConfig {
        title: APP_NAME.to_owned(),
        size: WINDOW_SIZE,
    };
    flux_window::run(config, Engine::start)?;
    Ok(())
}
