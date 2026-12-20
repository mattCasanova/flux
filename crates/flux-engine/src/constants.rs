use flux_log::LogConfig;

pub(crate) const APP_NAME: &str = "Flux";
// Its folders' name, the old Flux's, so both read one settings file.
pub(crate) const FOLDER: &str = "flux";
pub(crate) const LOG: LogConfig = LogConfig {
    app_name: APP_NAME,
    file_name: FOLDER,
    version: env!("CARGO_PKG_VERSION"),
    commit: env!("FLUX_GIT_SHA"),
    issues_url: concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new"),
};
