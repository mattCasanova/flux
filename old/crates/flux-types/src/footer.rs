//! The footer strip along the foot of a tab. The app makes the words
//! and their colors. The renderer draws each chip and answers which
//! one a point is over.

use crate::Color;

/// What the strip shows, made by the app.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FooterView {
    /// The chips, left to right.
    pub chips: Vec<Chip>,
}

/// One chip of the strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    /// What it says.
    pub kind: ChipKind,
    /// Its words. A folder too long for its room is cut from its start,
    /// so its last name stays; a branch from its end. Changes are never
    /// cut: shown whole or not at all. Their words are read a word at
    /// a time: one that starts with `+` is drawn as added, one with
    /// `−` as removed, the rest as the count.
    pub text: String,
    /// Under the pointer: marked as a thing to press is.
    pub hovered: bool,
}

/// What a chip says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipKind {
    /// The shell's folder.
    Folder,
    /// Its git branch, or where its head is.
    Branch,
    /// How many files changed and how many lines ("3 · +120 −14").
    Changes,
}

/// The colors of the strip's chips, resolved by the app from the
/// theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FooterLook {
    /// The folder's icon and words.
    pub folder: Color,
    /// The branch's; washed thin, the ground of every chip.
    pub branch: Color,
    /// The changes chip's icon and count.
    pub count: Color,
    /// Its lines added (`+12`).
    pub added: Color,
    /// Its lines removed (`−3`).
    pub removed: Color,
}

impl FooterLook {
    /// The color of a chip's icon and of its plain words.
    #[must_use]
    pub const fn of(self, kind: ChipKind) -> Color {
        match kind {
            ChipKind::Folder => self.folder,
            ChipKind::Branch => self.branch,
            ChipKind::Changes => self.count,
        }
    }
}
