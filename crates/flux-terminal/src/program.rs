use flux_paneframe::{BlockId, Facts, ProgramSays, Progress, Stands};

use crate::notice::Notices;
use crate::progress;
use crate::status::{Asked, Records};

// All that the programs in a pane say of themselves, and are answered
// nothing for but the one fixed answer: what one is doing (`status.rs`),
// how far it has got (`progress.rs`), and the notices they put up
// (`notice.rs`).
#[derive(Debug, Default)]
pub(crate) struct Program {
    status: Records,
    progress: progress::Told,
    notices: Notices,
}

impl Program {
    // Takes in an OSC, with what gives the command that runs at its byte.
    pub(crate) fn hear<R>(&mut self, payload: &[u8], running: R) -> Option<Asked>
    where
        R: Fn() -> Option<BlockId>,
    {
        self.notices.hear(payload);
        self.progress.hear(payload, &running);
        self.status.hear(payload, &running)
    }

    // A progress report is the newer and the plainer word, and where
    // there is one it stands. Else a program at work that says in its
    // status how far it has got is taken at that. Its line of what goes
    // on is said while it works or waits for the person: at rest it is
    // the line of work that is over.
    //
    // Among the facts, as the command that runs stands: the facts that are
    // not a program's to say are none here, and whoever knows them sets
    // them.
    pub(crate) fn said(&self, running: Option<BlockId>) -> Facts {
        let lead = self.status.lead(running);
        let says = lead.map(|record| record.says);
        let at_work = lead.filter(|_| says == Some(ProgramSays::Working));
        let in_status = at_work.and_then(|record| record.done).map(|done| Progress {
            stands: Stands::Going,
            done: Some(done),
        });
        let wants_reading = matches!(says, Some(ProgramSays::Working | ProgramSays::Blocked));
        let (noticed, notice) = self.notices.said();
        Facts {
            says,
            progress: self.progress.progress(running).or(in_status),
            doing: lead
                .filter(|_| wants_reading)
                .and_then(|record| record.doing.clone()),
            noticed,
            notice,
            ..Facts::NONE
        }
    }
}
