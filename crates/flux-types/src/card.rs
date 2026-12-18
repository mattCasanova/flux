//! The card beside a sidebar entry: what its tab is doing, said in
//! full. The renderer draws it. The app decides the lines.

use crate::icon::Icon;
use crate::sidebar::TabStatus;

/// How much a line of the card stands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardTone {
    /// The thing to read first: the title.
    Strong,
    /// A plain fact: the folder, the branch, the command.
    Plain,
    /// Small print: the program in front.
    Dim,
}

/// One line of the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardLine {
    /// The icon before the text, if the line has one.
    pub icon: Option<Icon>,
    /// What the line says.
    pub text: String,
    /// How much the line stands out.
    pub tone: CardTone,
    /// When the text is too long, cut its start and keep its end: a
    /// folder's last names say more than its first.
    pub keep_end: bool,
}

/// The card for one sidebar entry, prepared by the app.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SidebarCard {
    /// The chip at the top: the tab's state and the words for it.
    /// `None` for a tab with nothing going on.
    pub state: Option<(TabStatus, String)>,
    /// The lines under the chip, top to bottom.
    pub lines: Vec<CardLine>,
}
