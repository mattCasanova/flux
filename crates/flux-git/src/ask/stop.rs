use std::io;
use std::process::Child;
use std::thread;

use crate::constants::TICK;

// What Flux can stop: git, or a stand-in in the tests.
pub(super) trait Process {
    fn kill(&mut self) -> io::Result<()>;
    // One that has is reaped, so no zombie is left.
    fn has_ended(&mut self) -> io::Result<bool>;
}

impl Process for Child {
    fn kill(&mut self) -> io::Result<()> {
        Self::kill(self)
    }

    fn has_ended(&mut self) -> io::Result<bool> {
        Ok(self.try_wait()?.is_some())
    }
}

// A kill, then a wait that has a limit of its own, so a git the kill
// cannot end does not hold the caller. A kill that fails is said and the
// process waited for all the same: one that had ended already fails it.
pub(super) fn stop(process: &mut impl Process, tries: u32) {
    if let Err(error) = process.kill() {
        log::warn!("git could not be killed: {error}");
    }
    for _ in 0..tries {
        match process.has_ended() {
            Ok(true) => return,
            Ok(false) => thread::sleep(TICK),
            Err(error) => {
                log::warn!("git was killed, and could not be waited for: {error}");
                return;
            }
        }
    }
    log::warn!("git had not ended {tries} ticks after it was killed, and is left");
}

#[cfg(test)]
mod tests {
    use std::io::{self, ErrorKind};

    use flux_testlog::logged;
    use log::Level;

    use super::{Process, stop};

    // Ends at the look that many after the kill, if ever.
    struct Slow {
        kill: Option<ErrorKind>,
        looks_left: Option<u32>,
        killed: bool,
    }

    impl Process for Slow {
        fn kill(&mut self) -> io::Result<()> {
            self.killed = true;
            self.kill.map_or(Ok(()), |kind| Err(kind.into()))
        }

        fn has_ended(&mut self) -> io::Result<bool> {
            let Some(left) = &mut self.looks_left else {
                return Ok(false);
            };
            let ended = *left == 0;
            *left = left.saturating_sub(1);
            Ok(ended)
        }
    }

    fn warned(lines: &[(Level, String)]) -> Vec<&str> {
        let warned = lines.iter().filter(|(level, _)| *level == Level::Warn);
        warned.map(|(_, text)| text.as_str()).collect()
    }

    #[test]
    fn a_process_is_killed_and_waited_for_until_it_ends() {
        let mut process = Slow {
            kill: None,
            looks_left: Some(3),
            killed: false,
        };
        let ((), lines) = logged(|| stop(&mut process, 10));
        assert!(process.killed);
        assert_eq!(process.looks_left, Some(0));
        assert_eq!(warned(&lines), [""; 0]);
    }

    #[test]
    fn one_the_kill_does_not_end_is_left_and_said() {
        let mut process = Slow {
            kill: None,
            looks_left: None,
            killed: false,
        };
        let ((), lines) = logged(|| stop(&mut process, 4));
        assert_eq!(
            warned(&lines),
            ["git had not ended 4 ticks after it was killed, and is left"]
        );
    }

    #[test]
    fn one_that_had_ended_fails_the_kill_and_is_reaped_all_the_same() {
        let mut process = Slow {
            kill: Some(ErrorKind::InvalidInput),
            looks_left: Some(0),
            killed: false,
        };
        let ((), lines) = logged(|| stop(&mut process, 4));
        assert_eq!(warned(&lines).len(), 1);
        assert_eq!(process.looks_left, Some(0));
    }
}
