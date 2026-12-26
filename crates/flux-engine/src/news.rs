use flux_config::{WriteError, Written};
use flux_lookup::Found;
use flux_mux::PaneId;

use crate::branches::BranchRead;
use crate::completion::CompletionFound;
use crate::live::SettingsRead;
use crate::paths::PathsFound;

// What a thread other than the one that draws has to tell the
// engine. It never touches the state: it puts one of these in the
// engine's `Inbox`, and the engine hands it on when the loop wakes.
// Never print one whole, in the log or anywhere: news will come to
// hold what the person typed. The log gets its `kind`.
#[derive(Debug)]
pub enum News {
    NotSaved(NotSaved),
    // A pane's shell has something new to take: its screen changed,
    // or its facts, or it ended. Which pane, and nothing of what is
    // new: that is taken from the shell itself, on the thread that
    // draws. A shell sends no second one until the first is answered
    // by a take.
    Shell(PaneId),
    // The branch a prompt was drawn on, looked up as it was asked.
    Branch(BranchRead),
    // Commands run before, read from the files they are kept in.
    History(Found),
    // What a word in a pane's box may be completed to, looked up for a Tab.
    Completion(CompletionFound),
    // What of a line being typed is on the disk.
    Paths(PathsFound),
    Settings(SettingsRead),
}

impl News {
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::NotSaved(_) => "a setting not saved",
            Self::Shell(_) => "a shell with something new",
            Self::Branch(_) => "a branch read",
            Self::History(_) => "history read",
            Self::Completion(_) => "what a Tab asked for",
            Self::Paths(_) => "what is on the disk of a line typed",
            Self::Settings(_) => "the settings file, changed",
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{changes} is not saved")]
pub struct NotSaved {
    // As the settings file would hold them: `[sidebar] width = 300`.
    pub changes: String,
    #[source]
    pub cause: WriteError,
}

impl NotSaved {
    // None for a write that was made: that is no news.
    pub(crate) fn of(written: Written) -> Option<Self> {
        let changes = written.changes_listed();
        written.result.err().map(|cause| Self { changes, cause })
    }
}
