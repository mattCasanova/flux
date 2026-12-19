//! The engine's fixed values.

use flux_renderer::Color;

/// The app's name, shown in the window's title bar.
pub(crate) const APP_NAME: &str = "Flux";

/// The window's width, in points, when it opens.
pub(crate) const WINDOW_WIDTH: u32 = 1200;

/// The window's height, in points, when it opens.
pub(crate) const WINDOW_HEIGHT: u32 = 800;

/// What to log when `RUST_LOG` does not say.
pub(crate) const LOG_LEVEL: &str = "info";

/// The color the window is cleared to.
pub(crate) const CLEAR_COLOR: Color = Color::WHITE;
