pub(crate) const STATE_ENV: &str = "XDG_STATE_HOME";
pub(crate) const STATE_UNDER_HOME: &str = ".local/state";
pub(crate) const CRASHES_DIR: &str = "crashes";
pub(crate) const CRASH_REPORT_EXTENSION: &str = "log";

pub(crate) const LOG_ENV: &str = "RUST_LOG";
pub(crate) const DEFAULT_LOG_LEVEL: &str = "info";
pub(crate) const LOG_ROTATE_BYTES: u64 = 5 * 1024 * 1024;
pub(crate) const LOG_FILES_KEPT: usize = 3;
