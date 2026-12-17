//! The changes column as a model: each changed file as a card, in
//! three sections, and the rows of the cards on screen, made as the
//! renderer's `ChangesView` wants them.
//!
//! It is pure. It asks git nothing, reads no file and no clock, and
//! draws nothing: the app hands it what git said and what a person
//! did, and it answers with what to ask of git and what to do.
//! `words.rs` words its counts and states; `rows.rs` turns one diff
//! into rows, each reached by its index, so that only the rows on
//! screen are ever made.

mod rows;
mod words;

use std::path::PathBuf;

use flux_changes::path::GitPath;
use flux_changes::status::Entry;
use flux_git::{File, Side, Totals};

pub(crate) use words::{changes_chip, plus_minus};

/// What git listed of a repository, for the column to make its cards
/// from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Listed<'a> {
    /// Every file git listed, in git's order.
    pub(crate) files: &'a [File],
    /// Their sums.
    pub(crate) totals: Totals,
    /// The repository's filter drivers whose programs Flux did not run.
    pub(crate) filters_off: &'a [String],
    /// git printed more than Flux reads.
    pub(crate) cut: bool,
}

/// What the column says when git has not given it a list, or could
/// not give it a new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Says {
    /// The shell in front has not said which folder it is in.
    NoFolder,
    /// git is being asked.
    Reading,
    /// git could not answer, in these words.
    Failed(String),
}

/// A diff the column wants asked of git: one side of one file, for
/// one card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Want {
    /// The card it is for, to hand back with the ask's number.
    pub(crate) card: CardKey,
    /// The file, as git listed it.
    pub(crate) entry: Entry,
    /// Which of its changes.
    pub(crate) side: Side,
}

/// What the column wants of git after a change: diffs to ask, and the
/// numbers of asks to forget, whose cards left the screen or were
/// handed a number they could not take.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Wants {
    /// Diffs to ask, sixteen asks in flight at most.
    pub(crate) ask: Vec<Want>,
    /// Asks whose answers no card will take.
    pub(crate) forget: Vec<u64>,
}

/// Which section of the column a card is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Section {
    /// What is changed in the tree and not staged, and files in
    /// conflict.
    NotStaged,
    /// Files git does not track.
    New,
    /// What is staged.
    Staged,
}

/// A card's name: its section and its file's path. A file changed on
/// both sides has a card in each section, under two keys.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CardKey {
    section: Section,
    path: GitPath,
}

/// What a key pressed with the column in focus asks of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ColumnKey {
    /// The next card.
    Down,
    /// The card before.
    Up,
    /// Fold the selected card's diff away, or back.
    Toggle,
    /// Fold the selected card's diff away.
    Fold,
    /// Fold the selected card's diff back.
    Unfold,
    /// A screen less one row down.
    PageDown,
    /// A screen less one row up.
    PageUp,
    /// One row down.
    LineDown,
    /// One row up.
    LineUp,
    /// The top.
    Home,
    /// The last screen.
    End,
    /// Open the selected card's file.
    Open,
    /// Copy the selected card's path.
    CopyPath,
    /// Ask git again.
    Refresh,
    /// Give the focus back to the shell.
    Back,
}

/// What the app is to do after the column took a key, a press or the
/// wheel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Did {
    /// Nothing changed.
    Nothing,
    /// The column changed: draw it again.
    Redraw,
    /// Open this file, a path from the repository's root.
    Open(PathBuf),
    /// Copy this path, from the repository's root.
    CopyPath(PathBuf),
    /// Ask git again.
    Refresh,
    /// Give the focus back to the shell.
    Back,
}

/// The column's own keys: the key as the shortcuts screen shows it,
/// what it asks, and what it does in words. The scroll actions' keys
/// reach `PageDown`, `PageUp`, `LineDown` and `LineUp` as actions, and
/// are not listed here.
pub(crate) const COLUMN_KEYS: &[(&str, ColumnKey, &str)] = &[
    ("j", ColumnKey::Down, "Next file"),
    ("Down", ColumnKey::Down, "Next file"),
    ("k", ColumnKey::Up, "Previous file"),
    ("Up", ColumnKey::Up, "Previous file"),
    ("Space", ColumnKey::Toggle, "Fold or unfold the file"),
    ("Left", ColumnKey::Fold, "Fold the file"),
    ("Right", ColumnKey::Unfold, "Unfold the file"),
    ("Home", ColumnKey::Home, "Go to the top"),
    ("End", ColumnKey::End, "Go to the end"),
    ("Enter", ColumnKey::Open, "Open the file"),
    ("o", ColumnKey::Open, "Open the file"),
    ("c", ColumnKey::CopyPath, "Copy the file's path"),
    ("r", ColumnKey::Refresh, "Ask git again"),
    ("Esc", ColumnKey::Back, "Back to the shell"),
];

#[cfg(test)]
mod tests;
