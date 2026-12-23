use std::io;

use flexi_logger::DeferredNow;
use flexi_logger::filter::{LogLineFilter, LogLineWriter};
use log::{Level, Record};

use crate::constants::MODULE_SEPARATOR;

// Keeps some crates' lines out of the log unless they are warnings
// or errors, whatever level the environment asks for. A crate Flux
// did not write may log what it is handed (a terminal library logs
// what a program printed, at debug and at trace), and no line of
// the log may hold that. The level asked for cannot be trusted to
// keep such lines out: `RUST_LOG=trace` asks for them.
pub(crate) struct Quiet {
    pub(crate) crates: &'static [&'static str],
}

impl LogLineFilter for Quiet {
    fn write(
        &self,
        now: &mut DeferredNow,
        record: &Record<'_>,
        log_line_writer: &dyn LogLineWriter,
    ) -> io::Result<()> {
        if is_written(record.target(), record.level(), self.crates) {
            log_line_writer.write(now, record)
        } else {
            Ok(())
        }
    }
}

fn is_written(target: &str, level: Level, quiet: &[&str]) -> bool {
    level <= Level::Warn || !quiet.iter().any(|name| is_of(target, name))
}

// A line's target is the module that logged it: a crate's name, or
// that and a module's after it. A crate whose name only begins the
// same (`vte_generate_state_changes`) is another crate.
fn is_of(target: &str, name: &str) -> bool {
    target
        .strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(MODULE_SEPARATOR))
}

#[cfg(test)]
mod tests {
    use log::Level;

    use super::is_written;

    const QUIET: [&str; 2] = ["alacritty_terminal", "vte"];

    #[test]
    fn a_quiet_crates_line_below_a_warning_is_refused_from_any_of_its_modules() {
        for target in ["vte", "vte::ansi", "alacritty_terminal::term"] {
            for level in [Level::Info, Level::Debug, Level::Trace] {
                assert!(!is_written(target, level, &QUIET), "{target} at {level}");
            }
        }
    }

    #[test]
    fn a_quiet_crates_warning_or_error_is_kept() {
        for target in ["vte::ansi", "alacritty_terminal::term"] {
            for level in [Level::Warn, Level::Error] {
                assert!(is_written(target, level, &QUIET), "{target} at {level}");
            }
        }
    }

    // Whether debug was asked for is the logger's own to judge,
    // before a line comes this far.
    #[test]
    fn any_other_crates_line_is_kept_at_every_level() {
        for target in [
            "flux_engine::state",
            "flux_screenbuffer",
            "vte_other",
            "vtex::ansi",
        ] {
            for level in [Level::Error, Level::Info, Level::Debug, Level::Trace] {
                assert!(is_written(target, level, &QUIET), "{target} at {level}");
            }
        }
    }

    #[test]
    fn with_no_crate_named_every_line_is_kept() {
        assert!(is_written("vte::ansi", Level::Trace, &[]));
    }
}
