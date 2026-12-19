//! Flux: a GPU terminal with command blocks.
//!
//! The engine makes the window and starts it running.

mod constants;
mod engine;

use flux_window::WindowConfig;

use crate::constants::{APP_NAME, LOG_LEVEL, WINDOW_HEIGHT, WINDOW_WIDTH};
use crate::engine::Engine;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Kept until `main` returns: dropping the handle stops the logging.
    let _logger = flexi_logger::Logger::try_with_env_or_str(LOG_LEVEL)?.start()?;
    let config = WindowConfig {
        title: APP_NAME.to_owned(),
        width: WINDOW_WIDTH,
        height: WINDOW_HEIGHT,
    };
    flux_window::run(config, Engine::start)?;
    Ok(())
}
