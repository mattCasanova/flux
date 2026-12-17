//! Where in a layout file an error lies.

/// Where in a layout file [`super::Layout::validate`] found what it
/// refused: a tab or a group, by its place, counted from 0.
///
/// It is the context of the error, written "in tab 1" or "in group
/// 0", so a reader can find it on the error
/// (`anyhow::Error::downcast_ref`) and say which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Within {
    /// The tab at this place in the file's list.
    Tab(usize),
    /// The group at this place in the file's list of groups.
    Group(usize),
}

impl std::fmt::Display for Within {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tab(index) => write!(f, "in tab {index}"),
            Self::Group(number) => write!(f, "in group {number}"),
        }
    }
}
