use std::ffi::OsString;
use std::fmt;
use std::path::Path;

use flexi_logger::{Cleanup, Criterion, Duplicate, FileSpec, Logger, LoggerHandle, Naming};

use crate::constants::{CRASHES_DIR, DEFAULT_LOG_LEVEL, LOG_ENV, LOG_FILES_KEPT, LOG_ROTATE_BYTES};
use crate::crash;
use crate::error::LogError;
use crate::quiet::Quiet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LogConfig {
    pub app_name: &'static str,
    pub file_name: &'static str,
    pub version: &'static str,
    pub commit: &'static str,
    pub issues_url: &'static str,
    // Crates whose lines are written only when they are warnings or
    // errors, whatever level is asked for: those that log what they
    // are handed, which no line of the log may hold.
    pub warnings_only: &'static [&'static str],
}

#[must_use = "dropping it stops the log"]
pub struct Log {
    _handle: LoggerHandle,
}

impl fmt::Debug for Log {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Log").finish_non_exhaustive()
    }
}

// Logs and crash reports go in the one folder, which the caller
// chooses: this crate knows nothing of where an app keeps its files.
pub fn start(config: LogConfig, folder: &Path) -> Result<Log, LogError> {
    let crashes = folder.join(CRASHES_DIR);
    std::fs::create_dir_all(&crashes).map_err(|cause| LogError::Folder {
        path: crashes.clone(),
        cause,
    })?;
    let level = log_level(std::env::var_os(LOG_ENV))?;
    let handle = Logger::try_with_str(&level)
        .and_then(|logger| {
            logger
                .log_to_file(
                    FileSpec::default()
                        .directory(folder)
                        .basename(config.file_name),
                )
                .rotate(
                    Criterion::Size(LOG_ROTATE_BYTES),
                    Naming::Timestamps,
                    Cleanup::KeepLogFiles(LOG_FILES_KEPT),
                )
                .append()
                .duplicate_to_stderr(Duplicate::Warn)
                .filter(Box::new(Quiet {
                    crates: config.warnings_only,
                }))
                .format_for_files(flexi_logger::detailed_format)
                .start()
        })
        .map_err(|cause| LogError::Logger(Box::new(cause)))?;
    crash::install(crashes, config);
    log::info!(
        "{} {} ({}) starting (os={}, arch={}), log in {}",
        config.app_name,
        config.version,
        config.commit,
        std::env::consts::OS,
        std::env::consts::ARCH,
        folder.display(),
    );
    Ok(Log { _handle: handle })
}

// A value that is not text is refused, not guessed at.
fn log_level(named: Option<OsString>) -> Result<String, LogError> {
    named.map_or_else(
        || Ok(DEFAULT_LOG_LEVEL.to_owned()),
        |named| {
            named
                .into_string()
                .map_err(|raw| LogError::LevelNotText(raw.display().to_string()))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::log_level;

    #[test]
    fn an_unset_level_is_info_and_a_set_one_is_taken_as_it_is() {
        assert_eq!(log_level(None).expect("a level"), "info");
        assert_eq!(log_level(Some("debug".into())).expect("a level"), "debug");
        assert_eq!(
            log_level(Some("flux_engine=trace,warn".into())).expect("a level"),
            "flux_engine=trace,warn"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_level_that_is_not_text_is_refused() {
        use std::os::unix::ffi::OsStringExt;
        let raw = std::ffi::OsString::from_vec(b"de\xffbug".to_vec());
        let refused = log_level(Some(raw)).expect_err("not text");
        assert!(
            refused.to_string().starts_with("RUST_LOG is not text: de"),
            "{refused}"
        );
    }
}
