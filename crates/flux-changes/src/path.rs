use std::fmt::{self, Debug, Formatter};

use crate::error::Why;

// A file's path from its repository's root, as the bytes git gave: a name
// may hold any byte but `/` and NUL, so this is no text. It is never a path
// git does not print for a file in the repository, so one handed back to
// git names no file outside the root.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GitPath(Vec<u8>);

// A name is a person's, and what is printed here may be logged.
impl Debug for GitPath {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_tuple("GitPath").finish_non_exhaustive()
    }
}

impl GitPath {
    pub fn new(bytes: &[u8]) -> Result<Self, Why> {
        if bytes.is_empty() {
            return Err(Why::EmptyPath);
        }
        if bytes.starts_with(b"/") {
            return Err(Why::PathFromTheRoot);
        }
        if bytes.split(|byte| *byte == b'/').any(|part| part == b"..") {
            return Err(Why::PathLeadsOut);
        }
        Ok(Self(bytes.to_vec()))
    }
}
