use flux_log::LogConfig;
use flux_renderer::Color;
use flux_window::PointSize;

pub(crate) const APP_NAME: &str = "Flux";
pub(crate) const LOG: LogConfig = LogConfig {
    app_name: APP_NAME,
    folder: "flux",
    version: env!("CARGO_PKG_VERSION"),
    commit: env!("FLUX_GIT_SHA"),
    issues_url: concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new"),
};

pub(crate) const WINDOW_SIZE: PointSize = PointSize {
    width: 1200,
    height: 800,
};
pub(crate) const CLEAR_COLOR: Color = Color::WHITE;
