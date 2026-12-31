use flux_paneframe::{BlockId, HiddenBytes, ProgramSays, Progress, Stands};

use crate::progress;
use crate::status::{Asked, Records};

// All that the program in a pane says of itself, and is answered nothing
// for but the one fixed answer: what it is doing (`status.rs`) and how far
// it has got (`progress.rs`).
#[derive(Debug, Default)]
pub(crate) struct Program {
    status: Records,
    progress: progress::Told,
}

// What the command that runs has said, as it stands.
pub(crate) struct Said {
    pub(crate) says: Option<ProgramSays>,
    pub(crate) progress: Option<Progress>,
    pub(crate) doing: Option<HiddenBytes>,
}

impl Program {
    // Takes in an OSC, with what gives the command that runs at its byte.
    pub(crate) fn hear<R>(&mut self, payload: &[u8], running: R) -> Option<Asked>
    where
        R: Fn() -> Option<BlockId>,
    {
        self.progress.hear(payload, &running);
        self.status.hear(payload, &running)
    }

    // A progress report is the newer and the plainer word, and where
    // there is one it stands. Else a program at work that says in its
    // status how far it has got is taken at that. Its line of what goes
    // on is said while it works or waits for the person: at rest it is
    // the line of work that is over.
    pub(crate) fn said(&self, running: Option<BlockId>) -> Said {
        let lead = self.status.lead(running);
        let says = lead.map(|record| record.says);
        let at_work = lead.filter(|_| says == Some(ProgramSays::Working));
        let in_status = at_work.and_then(|record| record.done).map(|done| Progress {
            stands: Stands::Going,
            done: Some(done),
        });
        let wants_reading = matches!(says, Some(ProgramSays::Working | ProgramSays::Blocked));
        Said {
            says,
            progress: self.progress.progress(running).or(in_status),
            doing: lead
                .filter(|_| wants_reading)
                .and_then(|record| record.doing.clone()),
        }
    }
}
