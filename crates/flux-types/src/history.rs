//! The history panel: the commands run before, and the keys under
//! them. The renderer draws the panel. The app decides which
//! commands are on it.

/// What some keys do: the keys, each drawn as a key cap, and the
/// words after them ("to navigate").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyHint {
    /// The keys, each drawn as its own key cap.
    pub keys: Vec<String>,
    /// The words after the keys: what they do ("to navigate").
    pub does: String,
}

/// One command in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    /// The command line, as it was run.
    pub command: String,
    /// When it ran, in words ("2 hours ago"); empty if not known.
    pub when: String,
}

/// The list, placed by the app: it stands on `bottom` (the top of
/// the pane's input bar), from `x`, `width` pixels wide.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryPanel {
    /// Left edge of the panel, in pixels.
    pub x: f32,
    /// The y the panel stands on, in pixels: the top of the pane's
    /// input bar.
    pub bottom: f32,
    /// Width of the panel, in pixels.
    pub width: f32,
    /// The line over the rows: what this is, and what is being
    /// searched for if anything is.
    pub title: String,
    /// Oldest first. No more than fit above the bar.
    pub rows: Vec<HistoryRow>,
    /// The lit row, if any row is.
    pub selected: Option<usize>,
    /// The line under the rows: how to move and how to leave.
    pub hints: Vec<KeyHint>,
}
