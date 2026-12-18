//! The completion menu as the app asks for it: what is on offer,
//! where the menu hangs, and what its card says. Drawn in
//! [`super::popup`].

use crate::atlas::Icon;

/// Candidate kind for popup rendering: decides the text color, the
/// icon and the label at the end of the row.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PopupKind {
    /// A folder.
    Directory,
    /// A regular file.
    File,
    /// A symbolic link.
    Symlink,
    /// Anything else: the menu calls it "Special".
    Other,
    /// A repository's branch.
    Branch,
    /// The branch checked out.
    CurrentBranch,
}

impl PopupKind {
    /// The word shown after the name, so the kind does not rest on
    /// color alone.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Directory => "Directory",
            Self::File => "File",
            Self::Symlink => "Link",
            Self::Other => "Special",
            Self::Branch => "Branch",
            Self::CurrentBranch => "Checked out",
        }
    }

    /// The icon at the start of its row.
    pub(crate) const fn icon(self) -> Icon {
        match self {
            Self::Directory => Icon::Folder,
            Self::File | Self::Symlink | Self::Other => Icon::File,
            Self::Branch | Self::CurrentBranch => Icon::GitBranch,
        }
    }
}

/// More about the row stood on, for the card beside the menu: its
/// path, and a few facts each on a line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuDetail {
    /// In the terminal's font, on as many lines as it needs (up to
    /// three).
    pub path: String,
    /// In the UI font: the kind, the size, when it changed.
    pub facts: Vec<String>,
    /// Who may do what with it, as `ls -l` writes it (`rw-r--r--`):
    /// in the terminal's font, where its nine places line up.
    pub mode: Option<String>,
}

/// Which side of the cursor's row the completion menu stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuSide {
    /// Above it, the menu's last row nearest the cursor: where it
    /// goes when there is room.
    Above,
    /// Below it, the menu's first row nearest the cursor: in a pane
    /// too short to have room above.
    Below,
}

/// The completion menu to show: what is on offer, and where.
///
/// It belongs to one pane, wherever the sidebar and splits put
/// that, and stands above or below the cursor in that pane's input
/// bar. With nothing on offer there is no menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompletionMenu<'a> {
    /// The names on offer that are in view, each with its kind.
    pub candidates: &'a [(String, PopupKind)],
    /// Which of them is lit.
    pub selected: usize,
    /// The left edge of the pane's input bar, in pixels.
    pub pane_x: f32,
    /// The width of the pane's input bar, in pixels.
    pub pane_w: f32,
    /// The cursor's column in the input bar, prompt included.
    pub col: usize,
    /// The top of the cursor's row, in pixels.
    pub row_y: f32,
    /// Which side of the cursor's row it stands on. The app picks
    /// the side with room, and offers no more candidates than fit
    /// there ([`crate::Renderer::autocomplete_fit`]).
    pub side: MenuSide,
    /// The place of the lit entry in the whole list, from 1, and how
    /// many entries the list has, when `candidates` is not all of
    /// them: written under the rows ("14 of 30"), in a line as tall
    /// as a row. `None` when every entry is in view: no line.
    pub count: Option<(usize, usize)>,
    /// The top and the bottom, in pixels, that the card beside the
    /// menu stays between: its pane's, or the window's where the
    /// app let the menu out of its pane. A card that does not fit
    /// between them, clear of the line being typed, is not drawn.
    pub band: (f32, f32),
    /// What the card beside the menu says about the lit row, if
    /// anything.
    pub detail: Option<&'a MenuDetail>,
}
