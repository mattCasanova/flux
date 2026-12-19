use flux_log::LogConfig;
use flux_math::Size;
use flux_renderer::Color;
use flux_views::Theme;

pub(crate) const APP_NAME: &str = "Flux";
pub(crate) const LOG: LogConfig = LogConfig {
    app_name: APP_NAME,
    folder: "flux",
    version: env!("CARGO_PKG_VERSION"),
    commit: env!("FLUX_GIT_SHA"),
    issues_url: concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new"),
};

pub(crate) const WINDOW_SIZE: Size = Size::new(1200.0, 800.0);

// The old Flux's default theme, Tokyo Night Storm.
pub(crate) const THEME: Theme = Theme {
    background: Color::hex(0x24_28_3b),
    sidebar: Color::hex(0x1a_1c_2b),
    icon: Color::hex(0x8c_99_bf),
    tab: Color::hex(0x29_2e_47),
    tab_text: Color::hex(0x7a_a2_f7),
};

// What a tab is called by its folder.
pub(crate) const HOME_TITLE: &str = "~";
pub(crate) const ROOT_TITLE: &str = "/";
pub(crate) const NO_FOLDER_TITLE: &str = "shell";
