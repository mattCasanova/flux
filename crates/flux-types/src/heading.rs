//! A block's heading: the row over its command where Flux, not the
//! shell, says where it ran and how it went. Drawn as UI, never in
//! cells.

/// What git said of a repository, as a heading shows it: the branch
/// it was on, or the commit, and how much was changed (`3 · +120 −14`),
/// when anything was.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GitState {
    /// The branch, or the commit a detached head is on.
    pub branch: Option<String>,
    /// How much was changed, when anything was.
    pub changes: Option<String>,
}

/// What a block's heading says, and the row of the pane's grid it is
/// drawn on. A part not known is left out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Heading {
    /// The row of the grid it is drawn on: blank, just over the
    /// block's command.
    pub row: usize,
    /// The folder the command ran in, as it is shown.
    pub folder: Option<String>,
    /// The branch git was on when the command started.
    pub branch: Option<String>,
    /// How much was changed then: `3 · +120 −14`.
    pub changes: Option<String>,
    /// How long the command took, once it ended.
    pub time: Option<String>,
    /// The code a command that failed ended with.
    pub failed: Option<i32>,
}
