mod constants;

use std::env;
use std::fmt::Display;

use crate::constants::REQUIRE_GPU;

// No crate ships this one: it is only ever a `[dev-dependencies]`
// entry. It takes what opening the GPU gave, not a renderer, so the
// renderer's own tests can use it without depending on themselves.
//
// Where no GPU opens (Claude Code's sandbox, a machine with no driver)
// the test says SKIPPED and passes, unless FLUX_REQUIRE_GPU=1.
#[must_use]
pub fn or_skip<T, E: Display>(opened: Result<T, E>) -> Option<T> {
    or_skip_when(opened, env::var(REQUIRE_GPU).as_deref() == Ok("1"))
}

#[expect(
    clippy::print_stderr,
    reason = "a skipped test says so where `cargo test` shows it"
)]
fn or_skip_when<T, E: Display>(opened: Result<T, E>, required: bool) -> Option<T> {
    match opened {
        Ok(gpu) => Some(gpu),
        Err(error) => {
            assert!(
                !required,
                "{REQUIRE_GPU} is set, but no GPU could be opened: {error}"
            );
            eprintln!("SKIPPED: no GPU ({error})");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::or_skip_when;

    #[test]
    fn an_opened_gpu_is_handed_back() {
        assert_eq!(or_skip_when(Ok::<u8, &str>(7), true), Some(7));
    }

    #[test]
    fn with_no_gpu_the_test_is_skipped() {
        assert_eq!(or_skip_when(Err::<u8, &str>("no adapter"), false), None);
    }

    #[test]
    #[should_panic(expected = "no GPU could be opened: no adapter")]
    fn with_no_gpu_where_one_is_required_the_test_fails() {
        assert!(or_skip_when(Err::<u8, &str>("no adapter"), true).is_none());
    }
}
