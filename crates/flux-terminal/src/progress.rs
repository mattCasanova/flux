use flux_paneframe::{BlockId, Progress, Stands};
use flux_screenbuffer::OSC_BETWEEN_PARTS;

use crate::constants::{
    CONEMU, CONEMU_PROGRESS, PERCENT_MOST, PROGRESS_BUSY, PROGRESS_FAILED, PROGRESS_GONE,
    PROGRESS_PAUSED, PROGRESS_SET,
};

// How far the program in a pane says its work has got: ConEmu's report,
// `OSC 9 ; 4 ; how it stands ; percent`, which Ghostty, WezTerm and Windows
// Terminal read too. It stands as 1 (so much is done), 2 (it has failed),
// 3 (at work, and no saying how far), 4 (paused) or 0 (take it away).
//
// It is the word of one command, as a status report is (`status.rs`): a
// program that dies with its work half done leaves nothing behind once its
// command has ended, and what is said under no command stands for nothing.
#[derive(Debug, Default)]
pub(crate) struct Told {
    under: Option<BlockId>,
    progress: Option<Progress>,
}

impl Told {
    // Takes in an OSC, with the command that runs at its byte, which is
    // asked for only where the OSC is a report.
    pub(crate) fn hear<R>(&mut self, payload: &[u8], running: R)
    where
        R: FnOnce() -> Option<BlockId>,
    {
        let Some(report) = Report::read(payload) else {
            return;
        };
        let running = running();
        if self.under != running {
            self.progress = None;
            self.under = running;
        }
        let was = self.progress.and_then(|progress| progress.done);
        self.progress = match report {
            Report::Gone => None,
            Report::Stands(stands, done) => Some(Progress {
                stands,
                // One that fails or pauses need not say again how far it
                // had got.
                done: done.or_else(|| was.filter(|_| stands != Stands::Going)),
            }),
        };
    }

    pub(crate) fn progress(&self, running: Option<BlockId>) -> Option<Progress> {
        let said_under_it = running.is_some() && running == self.under;
        self.progress.filter(|_| said_under_it)
    }
}

enum Report {
    Gone,
    Stands(Stands, Option<u8>),
}

impl Report {
    // None for an OSC that is no such report, and for one that is not as
    // a report must be: that one changes nothing.
    fn read(payload: &[u8]) -> Option<Self> {
        let mut parts = payload.split(|byte| *byte == OSC_BETWEEN_PARTS);
        if parts.next() != Some(CONEMU.as_bytes()) || parts.next() != Some(CONEMU_PROGRESS) {
            return None;
        }
        let stands = parts.next()?;
        let done = match parts.next() {
            None | Some([]) => None,
            Some(digits) => Some(percent(digits)?),
        };
        if parts.next().is_some() {
            return None;
        }
        Some(match stands {
            _ if stands == PROGRESS_GONE => Self::Gone,
            _ if stands == PROGRESS_SET => Self::Stands(Stands::Going, Some(done.unwrap_or(0))),
            _ if stands == PROGRESS_FAILED => Self::Stands(Stands::Failed, done),
            _ if stands == PROGRESS_BUSY => Self::Stands(Stands::Going, None),
            _ if stands == PROGRESS_PAUSED => Self::Stands(Stands::Paused, done),
            _ => return None,
        })
    }
}

// Of a hundred: more than that is all of it, however long the number.
fn percent(digits: &[u8]) -> Option<u8> {
    let done = digits.iter().try_fold(0_u8, |done, digit| {
        let units = digit.checked_sub(b'0').filter(|units| *units < 10)?;
        Some(done.saturating_mul(10).saturating_add(units))
    })?;
    Some(done.min(PERCENT_MOST))
}
