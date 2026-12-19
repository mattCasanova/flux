mod constants;
mod engine;
mod keys;
mod pane;
mod state;

use std::process::ExitCode;

use flux_log::LogError;
use flux_window::WindowConfig;

use crate::constants::{APP_NAME, LOG, WINDOW_SIZE};
use crate::engine::Engine;

fn main() -> ExitCode {
    let _log = match flux_log::start(LOG) {
        Ok(log) => log,
        Err(error) => {
            tell_terminal(&error);
            return ExitCode::FAILURE;
        }
    };
    let config = WindowConfig {
        title: APP_NAME.to_owned(),
        size: WINDOW_SIZE,
    };
    match flux_window::run(config, Engine::start) {
        Ok(()) => {
            log::info!("{APP_NAME} closed");
            ExitCode::SUCCESS
        }
        Err(error) => {
            log::error!("{}", flux_log::chain(&error));
            ExitCode::FAILURE
        }
    }
}

#[expect(
    clippy::print_stderr,
    reason = "the log did not start, so the terminal is the only place left to say why"
)]
fn tell_terminal(error: &LogError) {
    eprintln!("{APP_NAME} could not start: {}", flux_log::chain(error));
}

#[cfg(test)]
mod tests {
    use flux_renderer::RenderError;
    use flux_window::RunError;

    #[test]
    fn a_failure_to_start_reads_each_cause_once() {
        let failure = RunError::Start(Box::new(RenderError::Device("out of memory".into())));
        assert_eq!(
            flux_log::chain(&failure),
            "the engine would not start: the GPU would not open: out of memory"
        );
    }
}
