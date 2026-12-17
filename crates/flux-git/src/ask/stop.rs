//! Stopping git: a kill, then a wait for it to end that has a limit
//! of its own, so a git the kill cannot end does not hold the caller.

use std::io;
use std::time::Duration;

use flux_work::Stopwatch;

use super::{TICK, Waited};

/// How long git may take to end once killed. A killed process ends at
/// once, unless the system holds it in a call that cannot be cut short
/// (a disk or a network mount that hangs). Past this, Flux stops
/// waiting for it and leaves it.
pub(super) const AFTER_KILL: Duration = Duration::from_secs(1);

/// A process Flux can stop: git, or a stand-in in the tests.
pub(super) trait Process {
    /// Send it `SIGKILL`.
    fn kill(&mut self) -> io::Result<()>;
    /// Whether it has ended; one that has is reaped.
    fn ended(&mut self) -> io::Result<bool>;
}

/// Kill `process` and reap it, waiting `room` at most for it to end.
/// A kill that fails is logged and the process reaped all the same:
/// one that had already ended fails the kill. One that has not ended
/// within `room` is left and logged, and the stop is a timeout.
pub(super) fn stop(process: &mut impl Process, room: Duration) -> Result<(), Waited> {
    if let Err(error) = process.kill() {
        log::warn!("git could not be killed: {error}");
    }
    let watch = Stopwatch::start();
    while !process.ended().map_err(Waited::Broken)? {
        if watch.past(room) {
            log::warn!(
                "git had not ended {} ms after it was killed, and is left",
                room.as_millis()
            );
            return Err(Waited::TimedOut);
        }
        std::thread::sleep(TICK);
    }
    Ok(())
}

/// git ran past its time limit and Flux stopped it: `stopped` is how
/// that went. It is a timeout either way.
pub(super) fn past_limit(stopped: Result<(), Waited>) -> Waited {
    logged(stopped, "ran past its time limit");
    Waited::TimedOut
}

/// git's answer was no longer wanted and Flux stopped it: `stopped`
/// is how that went. It is a cancel either way.
pub(super) fn cancelled(stopped: Result<(), Waited>) -> Waited {
    logged(stopped, "was no longer wanted");
    Waited::Cancelled
}

/// git printed past the cap and Flux stopped it: `stopped` is how that
/// went. What was read stands, cut, either way: it is git's output up
/// to the cap, which is whole as far as it goes (a reader leaves out
/// the record the cap cut in two), and Flux reads no more of it. A
/// git the kill did not end within [`AFTER_KILL`] does not make the
/// call a timeout: its time limit is not what ended it.
pub(super) fn past_cap(stopped: Result<(), Waited>) {
    logged(stopped, "printed past the cap");
}

/// Log a stop that broke, git having done `what` first. One that gave
/// up was logged where it gave up.
fn logged(stopped: Result<(), Waited>, what: &str) {
    match stopped {
        Ok(()) | Err(Waited::TimedOut | Waited::Cancelled) => {}
        Err(Waited::Broken(error)) => {
            log::warn!("git {what} and could not be stopped: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::time::Duration;

    use log::Level;

    use super::{Process, Waited, past_cap, past_limit, stop};

    /// A process whose kill fails with `kill_fails`, and which ends at
    /// the look after `ends_after` looks, or cannot be looked at.
    struct Fake {
        kill_fails: Option<&'static str>,
        ends_after: usize,
        broken: bool,
        looks: usize,
    }

    impl Fake {
        const fn new(kill_fails: Option<&'static str>, ends_after: usize) -> Self {
            Self {
                kill_fails,
                ends_after,
                broken: false,
                looks: 0,
            }
        }
    }

    impl Process for Fake {
        fn kill(&mut self) -> io::Result<()> {
            match self.kill_fails {
                Some(why) => Err(io::Error::other(why)),
                None => Ok(()),
            }
        }

        fn ended(&mut self) -> io::Result<bool> {
            self.looks += 1;
            if self.broken {
                return Err(io::Error::other("no child"));
            }
            Ok(self.looks > self.ends_after)
        }
    }

    const ROOM: Duration = Duration::from_millis(50);

    fn warned(log: &[(Level, String)]) -> Vec<&str> {
        log.iter()
            .filter(|(level, _)| *level == Level::Warn)
            .map(|(_, line)| line.as_str())
            .collect()
    }

    #[test]
    fn a_process_that_ends_once_killed_is_reaped() {
        let mut process = Fake::new(None, 3);
        let (stopped, log) = flux_testlog::logged(|| stop(&mut process, ROOM));
        assert!(stopped.is_ok(), "{stopped:?}");
        assert_eq!((process.looks, warned(&log)), (4, vec![]));
    }

    /// A process that had already ended fails the kill, and is still
    /// reaped.
    #[test]
    fn a_kill_that_fails_is_logged_and_the_process_reaped_all_the_same() {
        let mut process = Fake::new(Some("no such process"), 0);
        let (stopped, log) = flux_testlog::logged(|| stop(&mut process, ROOM));
        assert!(stopped.is_ok(), "{stopped:?}");
        assert_eq!(process.looks, 1, "it was reaped");
        assert_eq!(warned(&log), ["git could not be killed: no such process"]);
    }

    /// One that does not end is left once the room is past, and the
    /// stop is a timeout. (It would end at last, after some seconds:
    /// a stop with no limit of its own returns then, and this fails.)
    #[test]
    fn a_process_that_does_not_end_once_killed_is_left_after_the_room() {
        let mut process = Fake::new(None, 5_000);
        let (stopped, log) = flux_testlog::logged(|| stop(&mut process, ROOM));
        let Err(Waited::TimedOut) = stopped else {
            panic!("{stopped:?}")
        };
        assert!(process.looks < 5_000, "{} looks", process.looks);
        assert_eq!(
            warned(&log),
            ["git had not ended 50 ms after it was killed, and is left"]
        );
    }

    #[test]
    fn a_process_that_cannot_be_looked_at_is_broken() {
        let mut process = Fake {
            broken: true,
            ..Fake::new(None, 0)
        };
        let stopped = stop(&mut process, ROOM);
        let Err(Waited::Broken(error)) = stopped else {
            panic!("{stopped:?}")
        };
        assert_eq!(error.to_string(), "no child");
    }

    /// The call is a cut whatever the stop gave (`past_cap` returns
    /// nothing to make it else); a stop that broke is logged.
    #[test]
    fn past_the_cap_a_stop_that_broke_is_logged() {
        let broken = Err(Waited::Broken(io::Error::other("no child")));
        let ((), log) = flux_testlog::logged(|| past_cap(broken));
        assert_eq!(
            warned(&log),
            ["git printed past the cap and could not be stopped: no child"]
        );
        for stopped in [Ok(()), Err(Waited::TimedOut)] {
            let ((), log) = flux_testlog::logged(|| past_cap(stopped));
            assert_eq!(log, []);
        }
    }

    #[test]
    fn past_the_limit_it_is_a_timeout_however_the_stop_went() {
        let broken = Err(Waited::Broken(io::Error::other("no child")));
        let (waited, log) = flux_testlog::logged(|| past_limit(broken));
        let Waited::TimedOut = waited else {
            panic!("{waited:?}")
        };
        assert_eq!(
            warned(&log),
            ["git ran past its time limit and could not be stopped: no child"]
        );
        for stopped in [Ok(()), Err(Waited::TimedOut)] {
            let (waited, log) = flux_testlog::logged(|| past_limit(stopped));
            let Waited::TimedOut = waited else {
                panic!("{waited:?}")
            };
            assert_eq!(log, []);
        }
    }
}
