use flux_renderer::Color;
use flux_window::PointSize;

pub(crate) const APP_NAME: &str = "Flux";
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const COMMIT: &str = env!("FLUX_GIT_SHA");
pub(crate) const ISSUES_URL: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new");

pub(crate) const WINDOW_SIZE: PointSize = PointSize {
    width: 1200,
    height: 800,
};
pub(crate) const CLEAR_COLOR: Color = Color::WHITE;

pub(crate) const STATE_ENV: &str = "XDG_STATE_HOME";
pub(crate) const STATE_UNDER_HOME: &str = ".local/state";
pub(crate) const APP_DIR: &str = "flux";
pub(crate) const CRASHES_DIR: &str = "crashes";
pub(crate) const CRASH_REPORT_EXTENSION: &str = "log";

pub(crate) const LOG_ENV: &str = "RUST_LOG";
pub(crate) const DEFAULT_LOG_LEVEL: &str = "info";
pub(crate) const LOG_FILE_BASENAME: &str = "flux";
pub(crate) const LOG_ROTATE_BYTES: u64 = 5 * 1024 * 1024;
pub(crate) const LOG_FILES_KEPT: usize = 3;
