use std::time::{Duration, Instant};

use flux_paneframe::BlockId;

// The command that runs in a pane, and since when. A shell says that
// one runs and not when it began, and only the engine reads the clock:
// so it is stamped at the end of the change in which it was first seen,
// a moment after it began, or where its pane was behind then, when that
// is next shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RunTime {
    block: Option<BlockId>,
    stamp: Option<Stamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    since: Instant,
    // When its time next reads another.
    due: Instant,
}

impl Stamp {
    // Its time is said in whole seconds (`flux-views`, `took.rs`), so it
    // reads another at each whole one after it began, whatever moment
    // this is asked at.
    fn at(since: Instant, now: Instant) -> Self {
        let whole = now.saturating_duration_since(since).as_secs();
        Self {
            since,
            due: since + Duration::from_secs(whole + 1),
        }
    }
}

impl RunTime {
    // As a take said. Another command than the last has no stamp yet.
    pub(crate) fn seen(&mut self, running: Option<BlockId>) {
        if self.block != running {
            *self = Self {
                block: running,
                stamp: None,
            };
        }
    }

    pub(crate) fn stamp(&mut self, now: Instant) {
        if self.block.is_some() && self.stamp.is_none() {
            self.stamp = Some(Stamp::at(now, now));
        }
    }

    pub(crate) fn since(&self) -> Option<Instant> {
        self.stamp.map(|stamp| stamp.since)
    }

    pub(crate) fn next_tick(&self) -> Option<Instant> {
        self.stamp.map(|stamp| stamp.due)
    }

    // True when its time reads another than at the last that was.
    pub(crate) fn tick(&mut self, now: Instant) -> bool {
        let Some(stamp) = self.stamp.as_mut().filter(|stamp| now >= stamp.due) else {
            return false;
        };
        *stamp = Stamp::at(stamp.since, now);
        true
    }
}
