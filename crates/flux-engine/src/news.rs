use flux_config::{WriteError, Written};

// What a thread other than the one that draws has to tell the
// engine. It never touches the state: it puts one of these in the
// engine's `Inbox`, and the engine hands it on when the loop wakes.
// Never print one whole, in the log or anywhere: news will come to
// hold what the person typed. The log gets its `kind`.
#[derive(Debug)]
pub enum News {
    NotSaved(NotSaved),
}

impl News {
    pub(crate) const fn kind(&self) -> &'static str {
        match self {
            Self::NotSaved(_) => "a setting not saved",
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
