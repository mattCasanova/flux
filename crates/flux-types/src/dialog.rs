//! What a dialog asks. The renderer draws the box. The app decides
//! the words and what an answer does.

/// What to ask.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dialog {
    /// The question, or the fact that raises it.
    pub title: String,
    /// What the answer bears on, a line each, under the title.
    pub lines: Vec<String>,
    /// The button that goes ahead.
    pub confirm: String,
    /// The button that leaves everything as it is.
    pub cancel: String,
    /// A dim line beside the buttons: the keys that answer.
    pub hint: String,
}

/// What of the dialog a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogHit {
    /// No dialog there: the dimmed window, or no dialog at all.
    Outside,
    /// The box, but neither button.
    Panel,
    /// The button that goes ahead.
    Confirm,
    /// The button that leaves everything as it is.
    Cancel,
}
