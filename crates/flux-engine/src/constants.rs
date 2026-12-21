use std::time::Duration;

use flux_log::LogConfig;

pub(crate) const APP_NAME: &str = "Flux";
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
// Its folders' name, the old Flux's, so both read one settings file.
pub(crate) const FOLDER: &str = "flux";
pub(crate) const LOG: LogConfig = LogConfig {
    app_name: APP_NAME,
    file_name: FOLDER,
    version: VERSION,
    commit: env!("FLUX_GIT_SHA"),
    issues_url: concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new"),
};

// The old Flux's: how close together a key and a menu pick of one
// action count as one press sent twice. Far shorter than a held
// key's repeat.
pub(crate) const SAME_PRESS: Duration = Duration::from_millis(30);
