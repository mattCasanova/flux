//! A page of Flux's own, shown in place of the panes. The settings
//! screen is one. The renderer decides where everything goes and
//! draws it.

use crate::Control;

/// What to show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageView {
    /// Names of the sections, top to bottom.
    pub sections: Vec<String>,
    /// The section whose rows are shown.
    pub section: usize,
    /// Heading over the rows.
    pub heading: String,
    /// The chosen section's rows, all of them: `first_row` says
    /// where the ones on screen start.
    pub rows: Vec<PageRow>,
    /// The row the keyboard is on, if any.
    pub focus: Option<usize>,
    /// Dim line under the section list: where settings are kept.
    pub footer: String,
    /// Rows scrolled off the top.
    pub first_row: usize,
}

/// One row of a page: a setting's name, what it does, and its control.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageRow {
    /// The setting's name.
    pub label: String,
    /// One line saying what the setting does.
    pub detail: String,
    /// What the row offers to change its value.
    pub control: Control,
}

/// The part of a row a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowPart {
    /// The row, but none of its control.
    Body,
    /// The control itself (a toggle, a choice, a field, a button).
    Control,
    /// A stepper's lower button.
    Less,
    /// A stepper's raise button.
    More,
}

/// What of the page a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageHit {
    /// No page there (or no page at all).
    Outside,
    /// The page, but nothing on it that can be pressed.
    Page,
    /// A section's name in the list on the left: its index in
    /// `PageView::sections`.
    Section(usize),
    /// A row, and which part of it: its index in `PageView::rows`.
    Row(usize, RowPart),
}
