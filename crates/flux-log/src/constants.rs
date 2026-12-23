pub(crate) const CRASHES_DIR: &str = "crashes";
pub(crate) const CRASH_REPORT_EXTENSION: &str = "log";

pub(crate) const LOG_ENV: &str = "RUST_LOG";
pub(crate) const DEFAULT_LOG_LEVEL: &str = "info";
pub(crate) const LOG_ROTATE_BYTES: u64 = 5 * 1024 * 1024;
pub(crate) const LOG_FILES_KEPT: usize = 3;

// What stands between a crate's name and a module's in the target
// of a line of the log.
pub(crate) const MODULE_SEPARATOR: &str = "::";
