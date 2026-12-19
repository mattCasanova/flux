//! Flux: a GPU terminal with command blocks.
//!
//! The engine makes the window and starts it running.

mod engine;
mod gpu;

use flux_window::WindowConfig;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Kept until `main` returns: dropping the handle stops the logging.
    let _logger = flexi_logger::Logger::try_with_env_or_str("info")?.start()?;
    let config = WindowConfig {
        title: "Flux".to_owned(),
        width: 1200,
        height: 800,
    };
    flux_window::run(config, engine::Engine::start)?;
    Ok(())
}
