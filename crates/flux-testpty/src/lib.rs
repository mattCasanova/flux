mod constants;

use std::env;
use std::error::Error;

use crate::constants::REQUIRE_PTY;
pub use crate::constants::{
    BACKGROUND_SAID, BACKGROUND_SCRIPT, NO_PERL, WINDOW_SIZE_FILE, WINDOW_SIZE_SCRIPT,
};

// No crate ships this one: it is only ever a `[dev-dependencies]`
// entry. It takes what starting on a PTY gave, and who says whether
// an error is "this cannot run here", so it names neither the PTY's
// crate nor the shell session's, and each can use it in its own
// tests.
//
// Where no PTY opens (Claude Code's sandbox), or the shell a test is
// about is not on the machine, the test says SKIPPED and why, and
// passes, unless FLUX_REQUIRE_PTY=1. Only what the caller names skips:
// a start that failed for any other reason is handed back with the
// rest, for the test to judge, so a broken start never passes as a
// skipped test.
#[must_use]
pub fn or_skip<T, E, N>(started: Result<T, E>, cannot_here: N) -> Option<Result<T, E>>
where
    E: Error,
    N: Fn(&E) -> bool,
{
    or_skip_when(
        started,
        cannot_here,
        env::var(REQUIRE_PTY).as_deref() == Ok("1"),
    )
}

#[expect(
    clippy::print_stderr,
    reason = "a skipped test says so where `cargo test` shows it"
)]
fn or_skip_when<T, E, N>(
    started: Result<T, E>,
    cannot_here: N,
    required: bool,
) -> Option<Result<T, E>>
where
    E: Error,
    N: Fn(&E) -> bool,
{
    match started {
        Err(error) if cannot_here(&error) => {
            let why = chain(&error);
            assert!(
                !required,
                "{REQUIRE_PTY} is set, but this cannot run here: {why}"
            );
            eprintln!("SKIPPED: it cannot run here: {why}");
            None
        }
        judged => Some(judged),
    }
}

// The error and each cause after it: the last is the system's own
// word for why no PTY opens here.
fn chain(error: &dyn Error) -> String {
    let mut said = error.to_string();
    let mut cause = error.source();
    while let Some(next) = cause {
        said.push_str(": ");
        said.push_str(&next.to_string());
        cause = next.source();
    }
    said
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fmt;

    use super::or_skip_when;

    #[derive(Debug, PartialEq, Eq)]
    enum Failed {
        NoPty,
        NoProgram,
    }

    #[derive(Debug)]
    struct NotPermitted;

    impl fmt::Display for NotPermitted {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("not permitted")
        }
    }

    impl Error for NotPermitted {}

    impl fmt::Display for Failed {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(match self {
                Self::NoPty => "no PTY",
                Self::NoProgram => "no such program",
            })
        }
    }

    impl Error for Failed {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            match self {
                Self::NoPty => Some(&NotPermitted),
                Self::NoProgram => None,
            }
        }
    }

    fn is_no_pty(error: &Failed) -> bool {
        *error == Failed::NoPty
    }

    #[test]
    fn what_started_is_handed_back() {
        assert_eq!(
            or_skip_when(Ok::<u8, Failed>(7), is_no_pty, true),
            Some(Ok(7))
        );
    }

    #[test]
    fn with_no_pty_the_test_is_skipped() {
        assert_eq!(
            or_skip_when(Err::<u8, Failed>(Failed::NoPty), is_no_pty, false),
            None
        );
    }

    #[test]
    #[should_panic(expected = "this cannot run here: no PTY: not permitted")]
    fn with_no_pty_where_one_is_required_the_test_fails_and_says_the_cause() {
        assert!(or_skip_when(Err::<u8, Failed>(Failed::NoPty), is_no_pty, true).is_none());
    }

    // On a build that skipped at any error, a start that is broken
    // would pass every test that needs it.
    #[test]
    fn a_start_that_failed_for_another_reason_is_handed_back_and_not_skipped() {
        for required in [false, true] {
            assert_eq!(
                or_skip_when(Err::<u8, Failed>(Failed::NoProgram), is_no_pty, required),
                Some(Err(Failed::NoProgram))
            );
        }
    }
}
