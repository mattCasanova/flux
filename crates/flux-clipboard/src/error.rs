use std::error::Error as StdError;
use std::fmt::{self, Display, Formatter};

use thiserror::Error;

// The library's own error is the cause, behind `dyn Error`: its
// type stays in this crate.
pub(crate) type Cause = Box<dyn StdError + Send + Sync>;

#[derive(Debug, Error)]
pub enum ClipboardError {
    #[error("the clipboard could not be opened")]
    NotOpened(#[source] Cause),
    #[error("the clipboard's {kind} could not be read")]
    NotRead {
        kind: Kind,
        #[source]
        cause: Cause,
    },
    #[error("nothing could be put on the clipboard")]
    Refused(#[source] Cause),
}

// The three things a clipboard is asked for, one read each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Files,
    Text,
    Picture,
}

impl Display for Kind {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Files => "files",
            Self::Text => "text",
            Self::Picture => "picture",
        })
    }
}
