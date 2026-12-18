//! What a changes column shows: the rows, the marks, and the colors.
//!
//! Plain values. The renderer draws them and the cards crate makes
//! them. Neither depends on the other for these.

use crate::Color;

/// What the column shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangesView {
    /// The line at the top ("4 files · +6 −3").
    pub title: String,
    /// What the column says of itself.
    ///
    /// Not a repository, git missing, or a filter that did not run.
    /// Shown under the title; with no rows, in the middle of the column.
    pub note: Option<String>,
    /// The rows on screen, top to bottom, from `scroll_row`.
    ///
    /// No more than fit. Rows past those are not drawn.
    pub rows: Vec<ColumnRow>,
    /// How many rows the whole column has, on screen or not.
    pub content_rows: usize,
    /// How many rows are scrolled off the top.
    ///
    /// With `content_rows`, where the scrollbar's thumb is.
    pub scroll_row: usize,
    /// How many digits each column of line numbers is wide.
    ///
    /// The most any line of the whole diff needs, rows off screen
    /// too, so the text does not move as the column scrolls. No
    /// fewer than three are shown. A number with more is cut from
    /// its left after a `…`; the columns are never widened for it.
    pub digits: usize,
}

/// One row of the column.
///
/// `card` is the number for a file's card: a hit on the card's row
/// hands it back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnRow {
    /// A blank row, between two cards.
    Gap,
    /// The name of a group of cards ("Not staged") and how many it holds.
    Group {
        /// The group's name.
        name: String,
        /// How many cards are in it.
        count: usize,
    },
    /// A card's header: the file, what happened to it, and its counts.
    Header {
        /// The card.
        card: usize,
        /// The file's path.
        ///
        /// Cut from its start when it does not fit, so the file's
        /// name stays.
        path: String,
        /// What happened to the file.
        mark: ChangeMark,
        /// Lines added and removed.
        ///
        /// Not shown when both are 0.
        added: usize,
        /// Lines removed.
        removed: usize,
        /// Its diff is folded away: the chevron points right.
        collapsed: bool,
        /// The card the keys act on.
        ///
        /// It shows its Open and copy-path buttons, as the card under
        /// the pointer does.
        selected: bool,
        /// A word on the card's diff: "reading…", "binary", "too large", an error.
        ///
        /// Shown dim after the path, in the room the path and the
        /// rest of the header leave.
        note: Option<String>,
    },
    /// A hunk's first line (`@@ -1,4 +1,5 @@ fn main`).
    Hunk {
        /// The card.
        card: usize,
        /// The line as it is worded.
        text: String,
    },
    /// A line of the diff, with its numbers in the old and the new file.
    Line {
        /// The card.
        card: usize,
        /// Its place among the card's rows, as they are counted.
        ///
        /// A hit on the line hands it back.
        row: usize,
        /// Which file it is in.
        kind: LineKind,
        /// Its number in the old file, if it is there.
        old: Option<usize>,
        /// Its number in the new file, if it is there.
        new: Option<usize>,
        /// The line, its tabs already spaces.
        ///
        /// Cut at the column's edge.
        text: String,
        /// The file ends after it with no newline: a mark says so.
        no_newline: bool,
    },
    /// A stretch of lines that did not change, between two hunks.
    Fold {
        /// The card.
        card: usize,
        /// How many lines the stretch holds.
        hidden: usize,
    },
    /// The last row of a card whose diff was too long to keep whole.
    More {
        /// The card.
        card: usize,
        /// How many lines were left out.
        left_out: usize,
    },
}

/// What happened to a file, as the letter git gives it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeMark {
    /// Its lines changed (`M`).
    Modified,
    /// It is new (`A`).
    Added,
    /// It is gone (`D`).
    Deleted,
    /// It has a new path (`R`).
    Renamed,
    /// It is a copy of another file (`C`).
    Copied,
    /// A file became a link, or a link a file (`T`).
    TypeChanged,
    /// git does not track it (`?`).
    Untracked,
    /// A merge left it in conflict (`U`).
    Conflicted,
}

/// Which file a line of a diff is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// Both: a line around the change.
    Context,
    /// The new only: on the added color's band.
    Added,
    /// The old only: on the removed color's band.
    Removed,
}

/// What of a column a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangesHit {
    /// Not the column: outside its rect, or no column drawn.
    Outside,
    /// The column, but nothing on it that can be pressed.
    Column,
    /// A card's header, off its chevron and buttons.
    Header(usize),
    /// A card's chevron, which folds its diff away or back.
    Chevron(usize),
    /// A card's Open button.
    Open(usize),
    /// A card's copy-path button.
    CopyPath(usize),
    /// A line of a card's diff: the card, and the line's `row`.
    Line(usize, usize),
    /// A hunk's first line in a card.
    Hunk(usize),
    /// A stretch of a card's diff that did not change.
    Fold(usize),
    /// The row that says how many lines a card leaves out.
    More(usize),
}

/// The colors of a column's diff, and what the pointer is over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChangesLook {
    /// The `+` of an added line, the added count, the mark of a new file.
    pub added: Color,
    /// The band behind an added line.
    pub added_band: Color,
    /// The `−` of a removed line, the removed count, the mark of a file gone.
    pub removed: Color,
    /// The band behind a removed line.
    pub removed_band: Color,
    /// The mark of a file changed in place, renamed or copied.
    pub changed: Color,
    /// A hunk's first line.
    pub hunk: Color,
    /// What the pointer is over.
    ///
    /// Its card, if it is on one, shows its buttons, and a button or
    /// a chevron under it is lit.
    pub hover: ChangesHit,
}
