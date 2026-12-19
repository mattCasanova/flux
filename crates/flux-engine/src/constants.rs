use flux_log::LogConfig;
use flux_renderer::{Color, Rect};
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

pub(crate) const PANEL: Rect = Rect::new(80.0, 80.0, 640.0, 400.0);
pub(crate) const PANEL_COLOR: Color = Color::new(0.16, 0.17, 0.21, 1.0);
pub(crate) const MARKER_SIZE: f32 = 96.0;
pub(crate) const MARKER_COLOR: Color = Color::new(0.2, 0.5, 1.0, 0.6);
pub(crate) const MARKER_PRESSED_COLOR: Color = Color::new(1.0, 0.45, 0.2, 0.8);
