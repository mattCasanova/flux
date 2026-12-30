mod constants;

use std::env;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::constants::{
    ASKS_ITS_VERSION, BASH_PLACES, FISH_OLDEST, FISH_PLACES, REQUIRE_PTY, SAYS_ITS_VERSION,
};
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

// The fish a test of Flux's script for it starts, where this machine
// has one the script sends marks in. Where it has none the test says
// SKIPPED and passes, whatever is required: no check installs a fish,
// as CI does zsh, and many a machine has none.
#[must_use]
#[expect(
    clippy::print_stderr,
    reason = "a skipped test says so where `cargo test` shows it"
)]
pub fn fish() -> Option<PathBuf> {
    let found = FISH_PLACES
        .iter()
        .map(Path::new)
        .find(|place| is_new_enough(place));
    if found.is_none() {
        eprintln!("SKIPPED: this machine has no fish, or none as new as {FISH_OLDEST}");
    }
    found.map(Path::to_path_buf)
}

fn is_new_enough(fish: &Path) -> bool {
    let Ok(said) = Command::new(fish).arg(ASKS_ITS_VERSION).output() else {
        return false;
    };
    first_number(&String::from_utf8_lossy(&said.stdout)).is_some_and(|first| first >= FISH_OLDEST)
}

// Of what it says of itself, `fish, version 4.9.3`: the last word's
// first number.
fn first_number(said: &str) -> Option<u32> {
    let version = said.split_whitespace().next_back()?;
    version.split('.').next()?.parse().ok()
}

// A bash on this machine, and the first number of its version: what a
// bash can do for Flux's script turns on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bash {
    pub program: PathBuf,
    pub version: u32,
}

// Each bash a test of Flux's script for it starts, a Mac's old one and
// a newer one where both are there. With none the test says SKIPPED.
#[must_use]
#[expect(
    clippy::print_stderr,
    reason = "a skipped test says so where `cargo test` shows it"
)]
pub fn bashes() -> Vec<Bash> {
    let mut seen = Vec::new();
    let mut found = Vec::new();
    for place in BASH_PLACES.iter().map(Path::new) {
        let Ok(real) = place.canonicalize() else {
            continue;
        };
        let Some(version) = bash_version(place) else {
            continue;
        };
        if !seen.contains(&real) {
            seen.push(real);
            found.push(Bash {
                program: place.to_path_buf(),
                version,
            });
        }
    }
    if found.is_empty() {
        eprintln!("SKIPPED: this machine has no bash");
    }
    found
}

fn bash_version(bash: &Path) -> Option<u32> {
    let said = Command::new(bash).args(SAYS_ITS_VERSION).output().ok()?;
    String::from_utf8_lossy(&said.stdout).trim().parse().ok()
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

    use super::{first_number, or_skip_when};

    #[test]
    fn a_fishs_first_number_is_read_from_what_it_says_of_itself() {
        assert_eq!(first_number("fish, version 4.9.3\n"), Some(4));
        assert_eq!(first_number("fish, version 3.7.0\n"), Some(3));
        assert_eq!(first_number("fish, version 4.1.0-218-gabc\n"), Some(4));
        assert_eq!(first_number(""), None);
        assert_eq!(first_number("no such option"), None);
    }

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
