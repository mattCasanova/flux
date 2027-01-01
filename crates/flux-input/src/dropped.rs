use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;

// A file dragged from another program and let go over the window.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Dropped {
    pub file: PathBuf,
}

// As a key's: where a person keeps a file is theirs, so its path is
// never printed, nor how long it is, and no line of the log can hold it.
impl Debug for Dropped {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str("Dropped(hidden)")
    }
}
