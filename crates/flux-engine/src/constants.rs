use flux_log::LogConfig;
use flux_math::Size;

pub(crate) const APP_NAME: &str = "Flux";
pub(crate) const LOG: LogConfig = LogConfig {
    app_name: APP_NAME,
    folder: "flux",
    version: env!("CARGO_PKG_VERSION"),
    commit: env!("FLUX_GIT_SHA"),
    issues_url: concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new"),
};

pub(crate) const WINDOW_SIZE: Size = Size::new(1200.0, 800.0);

// What a tab is called by its folder.
pub(crate) const HOME_TITLE: &str = "~";
pub(crate) const ROOT_TITLE: &str = "/";
pub(crate) const NO_FOLDER_TITLE: &str = "shell";
