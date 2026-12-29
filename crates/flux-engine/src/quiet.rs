use std::mem;
use std::time::Instant;

use flux_paneframe::BlockId;

use crate::constants::{LOOKS_EVERY, QUIET_AFTER};
use crate::shell::Signs;

// Whether a command that runs is at work or waits for the person: the old
// Flux's guess, for a program that says nothing of itself. It waits once it
// reads keys as they are pressed and has written nothing for a while, as an
// agent or an editor at rest does, and a build that is merely slow never.
//
// No shell says when its program writes, and only the engine reads the
// clock. So the engine looks now and then at how much has been read of a
// command that runs, in a pane on screen or not: a look that finds no more
// is a quiet one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Quiet {
    block: Option<BlockId>,
    watch: Option<Watch>,
    // Keys were sent it since the last look.
    typed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Watch {
    reads: u64,
    // The last look that found it had written. None is none yet, which is
    // quiet from the start.
    wrote_at: Option<Instant>,
    due: Instant,
    waits: bool,
}

impl Watch {
    fn is_quiet(self, now: Instant) -> bool {
        self.wrote_at
            .is_none_or(|at| now.saturating_duration_since(at) >= QUIET_AFTER)
    }
}

impl Quiet {
    // As a take said. Another command than the last is not watched yet.
    pub(crate) fn seen(&mut self, running: Option<BlockId>) {
        if self.block != running {
            *self = Self {
                block: running,
                watch: None,
                typed: false,
            };
        }
    }

    // A command runs that no look has been taken at.
    pub(crate) const fn is_new(&self) -> bool {
        self.block.is_some() && self.watch.is_none()
    }

    // What had been read when it was first seen is its shell's and its own
    // start, and no work.
    pub(crate) fn stamp(&mut self, now: Instant, reads: u64) {
        if self.is_new() {
            self.watch = Some(Watch {
                reads,
                wrote_at: None,
                due: now + LOOKS_EVERY,
                waits: false,
            });
        }
    }

    pub(crate) const fn typed(&mut self) {
        self.typed = self.watch.is_some();
    }

    pub(crate) fn next_look(&self) -> Option<Instant> {
        self.watch.map(|watch| watch.due)
    }

    pub(crate) fn is_due(&self, now: Instant) -> bool {
        self.watch.is_some_and(|watch| now >= watch.due)
    }

    // True when it waits and did not, or the other way. What a quiet
    // program writes as keys are typed at it is its answer to them, the
    // echo of a key, and no work: the old Flux's rule. One at work stays
    // at work however much is typed at it.
    pub(crate) fn look(&mut self, now: Instant, signs: Signs) -> bool {
        let typed = mem::take(&mut self.typed);
        let Some(watch) = &mut self.watch else {
            return false;
        };
        let wrote = mem::replace(&mut watch.reads, signs.reads) != signs.reads;
        if wrote && !(typed && watch.is_quiet(now)) {
            watch.wrote_at = Some(now);
        }
        watch.due = now + LOOKS_EVERY;
        let waits = signs.reads_keys && watch.is_quiet(now);
        mem::replace(&mut watch.waits, waits) != waits
    }

    pub(crate) fn waits(&self) -> bool {
        self.watch.is_some_and(|watch| watch.waits)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use flux_blocks::{CommandLine, End, Scrollback};
    use flux_paneframe::BlockId;

    use super::Quiet;
    use crate::shell::Signs;

    const fn signs(reads: u64, reads_keys: bool) -> Signs {
        Signs {
            reads,
            reads_keys,
            asks_for_a_line: false,
        }
    }

    // The command that runs, and the one after it: only a shell's lines
    // name one.
    fn two_commands() -> [Option<BlockId>; 2] {
        let mut kept = Scrollback::new(1);
        let mut next = || {
            kept.start(&[], CommandLine::NotKnown, None);
            let runs = kept.running().map(|runs| runs.block);
            kept.end(
                &[],
                End::Known {
                    exit_code: 0_i32,
                    ran_for: None,
                },
            );
            runs
        };
        [next(), next()]
    }

    fn watched(start: Instant) -> Quiet {
        let mut quiet = Quiet::default();
        quiet.seen(two_commands()[0]);
        quiet.stamp(start, 4);
        quiet
    }

    #[test]
    fn it_waits_after_three_quiet_seconds_of_reading_keys_and_works_at_the_next_write() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut quiet = watched(start);
        assert!(!quiet.look(at(1), signs(5, true)), "it wrote");
        assert!(!quiet.look(at(2), signs(5, true)));
        assert!(!quiet.look(at(3), signs(5, true)));
        assert!(quiet.look(at(4), signs(5, true)) && quiet.waits());
        assert!(quiet.look(at(5), signs(6, true)) && !quiet.waits());
        assert_eq!(quiet.next_look(), Some(at(6)));
    }

    #[test]
    fn one_that_reads_no_keys_is_at_work_however_quiet() {
        let start = Instant::now();
        let mut quiet = watched(start);
        let later = start + Duration::from_secs(60);
        assert!(!quiet.look(later, signs(4, false)) && !quiet.waits());
    }

    #[test]
    fn what_a_quiet_one_writes_as_it_is_typed_at_is_no_work() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut quiet = watched(start);
        assert!(quiet.look(at(1), signs(4, true)), "quiet from the start");
        quiet.typed();
        assert!(!quiet.look(at(2), signs(5, true)) && quiet.waits());
        assert!(quiet.look(at(3), signs(6, true)), "written with no key");
        quiet.typed();
        assert!(!quiet.look(at(4), signs(7, true)) && !quiet.waits());
    }

    #[test]
    fn another_command_is_watched_from_its_own_start() {
        let start = Instant::now();
        let mut quiet = watched(start);
        assert!(quiet.look(start + Duration::from_secs(1), signs(4, true)));
        quiet.seen(two_commands()[1]);
        assert!(quiet.is_new() && !quiet.waits());
        quiet.seen(None);
        assert!(!quiet.is_new() && quiet.next_look().is_none());
    }
}
