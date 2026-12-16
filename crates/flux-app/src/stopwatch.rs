//! A stopwatch, for how long a piece of real work took, and whether
//! it has run past its time limit.
//!
//! Flux has one clock for what happens on screen, `App::now`, and
//! every moment that is compared with another comes from it. How
//! long a look at the disk took is a different question: it is asked
//! of the system's clock on both sides of the work, and a clock a
//! test has moved has nothing to say about it. So is how long a
//! program Flux waits on has run (`changes/ask.rs` gives up on a
//! `git` that runs too long).
//!
//! `Instant::now` is read here, in `App::now` and once in `App::new`,
//! and nowhere else. (`SystemTime::now`, the date and time of day,
//! is read where one is written down or shown: see `App::now`.)

use std::time::{Duration, Instant};

/// Started when made; read once, when the work is done, or asked
/// as the work goes whether it has run past a limit.
pub(crate) struct Stopwatch(Instant);

impl Stopwatch {
    /// A stopwatch running from now.
    pub(crate) fn start() -> Self {
        Self(Instant::now())
    }

    /// Whether it has run longer than `limit`.
    pub(crate) fn past(&self, limit: Duration) -> bool {
        self.0.elapsed() > limit
    }

    /// How long it has run.
    pub(crate) fn stop(self) -> Duration {
        self.0.elapsed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_no_more_than_the_time_around_it() {
        let before = Instant::now();
        let watch = Stopwatch::start();
        std::hint::black_box(());
        let took = watch.stop();
        assert!(took <= before.elapsed());
    }

    #[test]
    fn it_is_past_a_limit_once_the_limit_has_run_and_not_before() {
        let watch = Stopwatch::start();
        std::thread::sleep(Duration::from_millis(2));
        assert!(watch.past(Duration::from_millis(1)));
        assert!(!watch.past(Duration::from_secs(3600)));
    }
}
