use std::fmt;
use std::path::PathBuf;
use std::time::Instant;

use flux_lookup::LookupWorker;
use flux_mux::PaneId;

use crate::inbox::Messenger;
use crate::news::News;

// Who says what of a line being typed is on the disk, met at a trait as the
// branches are, so a test asks none. It is asked and never waits: the answer
// comes later, as news, and the line has its colors without it until then.
pub trait EnginePaths: fmt::Debug {
    fn look_at(&mut self, asked: PathsAsked, now: Instant);
}

impl EnginePaths for LookupWorker<PathsAsked> {
    fn look_at(&mut self, asked: PathsAsked, now: Instant) {
        self.ask(asked, now);
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct PathsAsked {
    pub pane: PaneId,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PathsFound {
    pub asked: PathsAsked,
    // Of each, whether anything is there.
    pub there: Vec<bool>,
}

// They are a person's words.
impl fmt::Debug for PathsAsked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} paths of {:?}, hidden", self.paths.len(), self.pane)
    }
}

// A link is there though what it leads to is not, and no link is followed to
// another disk to find out.
pub(crate) fn worker(messenger: Messenger) -> LookupWorker<PathsAsked> {
    LookupWorker::start(move |asked: PathsAsked| {
        let there = asked.paths.iter();
        let there = there.map(|path| path.symlink_metadata().is_ok()).collect();
        messenger.tell(News::Paths(PathsFound { asked, there }));
    })
}
