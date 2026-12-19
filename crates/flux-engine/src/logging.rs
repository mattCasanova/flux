use std::error::Error;
use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::PathBuf;

use flexi_logger::{
    Cleanup, Criterion, Duplicate, FileSpec, FlexiLoggerError, Logger, LoggerHandle, Naming,
};

use crate::constants::{
    COMMIT, CRASHES_DIR, DEFAULT_LOG_LEVEL, LOG_ENV, LOG_FILE_BASENAME, LOG_FILES_KEPT,
    LOG_ROTATE_BYTES, STATE_ENV, VERSION,
};
use crate::{crash, paths};

#[derive(Debug)]
pub(crate) enum LogError {
    NoHome,
    Folder { path: PathBuf, cause: io::Error },
    LevelNotText(String),
    Logger(FlexiLoggerError),
}

impl fmt::Display for LogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoHome => write!(
                f,
                "no folder for the log: neither {STATE_ENV} nor HOME names one"
            ),
            Self::Folder { path, .. } => write!(f, "could not make the folder {}", path.display()),
            Self::LevelNotText(raw) => write!(f, "{LOG_ENV} is not text: {raw}"),
            Self::Logger(_) => f.write_str("the log would not start"),
        }
    }
}

impl Error for LogError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Folder { cause, .. } => Some(cause),
            Self::Logger(cause) => Some(cause),
            Self::NoHome | Self::LevelNotText(_) => None,
        }
    }
}

// The handle stops the log when dropped: hold it until `main` returns.
pub(crate) fn start() -> Result<LoggerHandle, LogError> {
    let state = paths::state_dir(std::env::var_os(STATE_ENV), std::env::home_dir())
        .ok_or(LogError::NoHome)?;
    let crashes = state.join(CRASHES_DIR);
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
                        .directory(&state)
                        .basename(LOG_FILE_BASENAME),
                )
                .rotate(
                    Criterion::Size(LOG_ROTATE_BYTES),
                    Naming::Timestamps,
                    Cleanup::KeepLogFiles(LOG_FILES_KEPT),
                )
                .append()
                .duplicate_to_stderr(Duplicate::Warn)
                .format_for_files(flexi_logger::detailed_format)
                .start()
        })
        .map_err(LogError::Logger)?;
    crash::install(crashes);
    log::info!(
        "Flux {VERSION} ({COMMIT}) starting (os={}, arch={}), log in {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        state.display(),
    );
    Ok(handle)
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

// Each error's message leaves its cause out, so the chain reads once:
// "the engine would not start: the GPU would not open: out of memory".
pub(crate) fn chain(error: &(dyn Error + 'static)) -> String {
    let mut links = vec![error.to_string()];
    let mut next = error.source();
    while let Some(link) = next {
        links.push(link.to_string());
        next = link.source();
    }
    links.join(": ")
}

#[expect(
    clippy::print_stderr,
    reason = "the log did not start, so the terminal is the only place left to say why"
)]
pub(crate) fn report_without_log(error: &LogError) {
    eprintln!("Flux could not start: {}", chain(error));
}

#[cfg(test)]
mod tests {
    use flux_renderer::RenderError;
    use flux_window::RunError;

    use super::{LogError, chain, log_level};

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

    #[test]
    fn the_chain_reads_each_cause_once_from_the_top() {
        let failure = RunError::Start(Box::new(RenderError::Device("out of memory".into())));
        assert_eq!(
            chain(&failure),
            "the engine would not start: the GPU would not open: out of memory"
        );
    }

    #[test]
    fn an_error_with_no_cause_is_its_own_chain() {
        let error = LogError::NoHome;
        assert_eq!(chain(&error), error.to_string());
    }
}
