use std::time::Duration;

use crate::constants::{DAY, HOUR, MINUTE, SECOND, TENTH_OF_A_SECOND_MS};

// How long a command took, as its header says it: `7ms`, `0.4s`, and
// from a second on as `running` says it.
pub(crate) fn took(time: Duration) -> String {
    let ms = time.as_millis();
    if ms < TENTH_OF_A_SECOND_MS {
        return format!("{ms}ms");
    }
    if time.as_secs() < SECOND {
        return format!("0.{}s", ms / TENTH_OF_A_SECOND_MS);
    }
    in_two_units(time.as_secs())
}

// How long one has run so far, in whole seconds, as it is drawn again
// once a second. None for its first: most commands end within it, and
// have nothing to say yet.
pub(crate) fn running(time: Duration) -> Option<String> {
    let seconds = time.as_secs();
    (seconds >= SECOND).then(|| in_two_units(seconds))
}

// The largest unit there is any of, and the next under it: `3s`,
// `1m 12s`, `2h 5m`, `1d 3h`. What is left over is cut off, so no time
// is said before it has passed.
fn in_two_units(seconds: u64) -> String {
    match seconds {
        ..MINUTE => format!("{seconds}s"),
        MINUTE..HOUR => format!("{}m {}s", seconds / MINUTE, seconds % MINUTE),
        HOUR..DAY => format!("{}h {}m", seconds / HOUR, seconds % HOUR / MINUTE),
        DAY.. => format!("{}d {}h", seconds / DAY, seconds % DAY / HOUR),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{running, took};

    #[test]
    fn a_time_is_said_in_its_two_largest_units_and_never_before_it_has_passed() {
        for (ms, said) in [
            (0, "0ms"),
            (7, "7ms"),
            (99, "99ms"),
            (100, "0.1s"),
            (449, "0.4s"),
            (999, "0.9s"),
            (1_000, "1s"),
            (3_999, "3s"),
            (59_999, "59s"),
            (60_000, "1m 0s"),
            (72_000, "1m 12s"),
            (3_599_999, "59m 59s"),
            (3_600_000, "1h 0m"),
            (7_500_000, "2h 5m"),
            (97_200_000, "1d 3h"),
        ] {
            assert_eq!(took(Duration::from_millis(ms)), said, "{ms}");
        }
    }

    #[test]
    fn a_command_that_runs_says_whole_seconds_from_its_first() {
        let said = |ms| running(Duration::from_millis(ms));
        assert_eq!(said(999), None);
        assert_eq!(said(1_000).as_deref(), Some("1s"));
        assert_eq!(said(72_900).as_deref(), Some("1m 12s"));
    }
}
