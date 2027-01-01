use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;

use flux_math::Point;

// A file dragged from another program and let go over the window.
#[derive(Clone, PartialEq)]
pub struct Dropped {
    pub file: PathBuf,
    // None where the system does not say where it was let go.
    pub at: Option<Point>,
}

// As a key's: where a person keeps a file is theirs, so its path is
// never printed, nor how long it is, and no line of the log can hold it.
impl Debug for Dropped {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.at {
            Some(at) => write!(f, "Dropped(hidden, at {at:?})"),
            None => f.write_str("Dropped(hidden)"),
        }
    }
}
