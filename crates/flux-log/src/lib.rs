mod chain;
mod constants;
mod crash;
mod error;
mod logger;

pub use chain::chain;
pub use error::LogError;
pub use logger::{Log, LogConfig, start};
