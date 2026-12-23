use std::any::Any;
use std::backtrace::Backtrace;
use std::io;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::constants::CRASH_REPORT_EXTENSION;
use crate::logger::LogConfig;

// The hook keeps the folder it was given, so a crash does not have to
// work out a path from a broken state.
pub(crate) fn install(crashes: PathBuf, config: LogConfig) {
    let default_hook = std::panic::take_hook();
    // Only the first panic is reported. A panic inside a callback from
    // the system panics again on its way out ("cannot unwind"), and
    // that second one says nothing about the cause.
    let reported = AtomicBool::new(false);
    std::panic::set_hook(Box::new(move |info: &PanicHookInfo<'_>| {
        // The default hook prints the panic to the terminal first.
        default_hook(info);
        let message = payload_text(info.payload());
        let location = info
            .location()
            .map_or_else(|| "<unknown>".to_owned(), ToString::to_string);
        if reported.swap(true, Ordering::SeqCst) {
            log::error!("panicked again while crashing, at {location}: {message}");
            return;
        }
        let backtrace = Backtrace::force_capture().to_string();
        let report = report_text(&config, &location, &message, &backtrace);
        let written = write_report(&crashes, &report);
        match &written {
            Ok(path) => log::error!(
                "crashed at {location}: {message}; report in {}",
                path.display()
            ),
            Err(error) => log::error!("crashed at {location}: {message}; no report: {error}"),
        }
        tell_user(&config, &written);
    }));
}

fn payload_text(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "<a panic with no text>".to_owned())
}

fn report_text(config: &LogConfig, location: &str, message: &str, backtrace: &str) -> String {
    let title = format!("{} crash report", config.app_name);
    let underline = "=".repeat(title.chars().count());
    format!(
        "{title}\n\
         {underline}\n\
         \n\
         Version:   {}\n\
         Commit:    {}\n\
         OS:        {}\n\
         Arch:      {}\n\
         Location:  {location}\n\
         \n\
         Panic message:\n\
         {message}\n\
         \n\
         Backtrace:\n\
         {backtrace}\n",
        config.version,
        config.commit,
        std::env::consts::OS,
        std::env::consts::ARCH,
    )
}

fn write_report(crashes: &Path, report: &str) -> io::Result<PathBuf> {
    let name = format!("{}.{CRASH_REPORT_EXTENSION}", timestamp(unix_seconds()));
    let path = crashes.join(name);
    std::fs::write(&path, report)?;
    Ok(path)
}

fn unix_seconds() -> u64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(since) => since.as_secs(),
        Err(error) => {
            log::error!("the clock is before 1970 ({error}): the report is named for 1970");
            0
        }
    }
}

#[expect(
    clippy::print_stderr,
    reason = "what Flux says when it has crashed, to the terminal it was started from"
)]
fn tell_user(config: &LogConfig, written: &io::Result<PathBuf>) {
    eprintln!();
    eprintln!("⚡ {} crashed.", config.app_name);
    eprintln!();
    match written {
        Ok(path) => {
            eprintln!("A crash report was saved to:");
            eprintln!("  {}", path.display());
        }
        Err(error) => eprintln!("Writing the crash report also failed: {error}"),
    }
    eprintln!();
    eprintln!("Please open an issue at:");
    eprintln!("  {}", config.issues_url);
    eprintln!("and attach the crash report. Nothing was sent anywhere:");
    eprintln!("the report exists only on this machine.");
    eprintln!();
}

// yyyy-mm-ddTHH-MM-SS, UTC: a file name, so no colons. Written out by
// hand to keep a date crate out for one name.
fn timestamp(unix_seconds: u64) -> String {
    const SECONDS_PER_DAY: u64 = 86_400;
    let (year, month, day) = civil_from_days(unix_seconds / SECONDS_PER_DAY);
    let seconds = unix_seconds % SECONDS_PER_DAY;
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}-{:02}-{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60,
    )
}

// Howard Hinnant's days-to-civil algorithm (public domain), for days
// on or after 1970-01-01. Its years run March to February, so leap
// day comes last.
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::{payload_text, report_text, timestamp};
    use crate::logger::LogConfig;

    const CONFIG: LogConfig = LogConfig {
        app_name: "Flux",
        file_name: "flux",
        version: "1.2.3",
        commit: "abc1234",
        issues_url: "https://example.com/issues",
        warnings_only: &[],
    };

    #[test]
    fn the_epoch_is_the_first_second_of_1970() {
        assert_eq!(timestamp(0), "1970-01-01T00-00-00");
    }

    #[test]
    fn a_known_moment_is_named_to_the_second() {
        assert_eq!(timestamp(1_705_321_996), "2024-01-15T12-33-16");
    }

    #[test]
    fn leap_day_and_the_day_after_are_told_apart() {
        assert_eq!(timestamp(1_709_164_800), "2024-02-29T00-00-00");
        assert_eq!(timestamp(1_709_251_200), "2024-03-01T00-00-00");
    }

    #[test]
    fn the_last_second_of_a_year_is_still_that_year() {
        assert_eq!(timestamp(1_798_761_599), "2026-12-31T23-59-59");
    }

    #[test]
    fn a_panic_message_is_read_whether_it_was_borrowed_or_built() {
        assert_eq!(payload_text(&"index out of range"), "index out of range");
        assert_eq!(payload_text(&String::from("no GPU")), "no GPU");
        assert_eq!(payload_text(&42_i32), "<a panic with no text>");
    }

    #[test]
    fn the_report_names_the_build_the_place_and_the_message() {
        let report = report_text(&CONFIG, "src/engine.rs:10:5", "no GPU", "0: main");
        assert!(report.starts_with("Flux crash report\n=================\n"));
        assert!(report.contains("Version:   1.2.3"));
        assert!(report.contains("Commit:    abc1234"));
        assert!(report.contains("Location:  src/engine.rs:10:5"));
        assert!(report.contains("Panic message:\nno GPU\n"));
        assert!(report.contains("Backtrace:\n0: main\n"));
    }
}
