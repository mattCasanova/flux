use std::path::PathBuf;

use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum LaunchError {
    // A login shell runs under its program's own name, and a path
    // such as `/` or `..` has none.
    #[error("{0:?} names no program to start as a login shell")]
    NoName(PathBuf),
}
