//! What the window shows. The engine builds it. The renderer draws it.
//!
//! Fifteen regions so far: the footer strip, the sidebar, the
//! settings page, the palette, the changes columns, the notice, the
//! dialog, the title bar, the find bar, the history panel, the
//! sidebar card, the input bars, the completion menu, the panes
//! and the frames round them.

use crate::card::SidebarCard;
use crate::changes::{ChangesLook, ChangesView};
use crate::dialog::{Dialog, DialogHit};
use crate::history::HistoryPanel;
use crate::input_bar::InputBar;
use crate::notice::NoticeTone;
use crate::overlay::OverlayPanel;
use crate::page::{PageHit, PageView};
use crate::pane::PaneView;
use crate::popup::MenuStrip;
use crate::sidebar::{SidebarList, SidebarLook};
use crate::{FooterLook, FooterView, Rect, TerminalGrid};

/// What the window shows.
///
/// The renderer draws the regions here. Today that is the footer,
/// the sidebar, the settings page, the palette, the changes
/// columns, the notice, the dialog, the title bar, the find bar, the
/// history panel, the sidebar card, the input bars, the completion
/// menu, the panes and the frames round them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scene {
    /// The strip along the foot, when the window shows one.
    pub footer: Option<FooterStrip>,
    /// The tab panel on the left, when the window shows one.
    pub sidebar: Option<SidebarStrip>,
    /// The settings page, when the window shows one.
    pub page: Option<PageStrip>,
    /// The palette, the shortcut sheet, or a menu, when one is open.
    pub overlay: Option<OverlayStrip>,
    /// The changes columns on screen. Drawing paints these. A column
    /// not named here is left as it was.
    pub changes: Vec<ChangesStrip>,
    /// The notice, when one is up. Drawing paints it. None leaves
    /// the one up until it is taken down on its own.
    pub notice: Option<NoticeStrip>,
    /// The dialog, when one is up. Drawing paints it. None leaves
    /// the one up until it is taken down on its own.
    pub dialog: Option<DialogStrip>,
    /// The title bar, when the window shows one. Drawing paints it.
    /// None leaves the one up until it is taken down on its own.
    pub titlebar: Option<TitlebarStrip>,
    /// The find bar, when one is up. Drawing paints it. None leaves
    /// the one up until it is taken down on its own.
    pub find: Option<FindStrip>,
    /// The history panel, when one is up. Drawing paints it. None
    /// leaves the one up until it is taken down on its own.
    pub history: Option<HistoryPanel>,
    /// The card beside a sidebar entry, when one is up. Drawing
    /// paints it. None leaves the one up until it is taken down on
    /// its own.
    pub card: Option<CardStrip>,
    /// The input bars on screen. Drawing paints these. An empty
    /// list takes them down. None leaves the ones up until they
    /// are taken down on their own.
    pub bars: Option<Vec<InputBar>>,
    /// The completion menu, when one is up. Drawing paints it. None
    /// leaves the one up until it is taken down on its own.
    pub completion: Option<MenuStrip>,
    /// The panes on screen. Drawing paints these. A pane not named
    /// here is left as it was. An empty list does not take them down.
    pub panes: Vec<PaneStrip>,
    /// The lines round the panes. Drawing paints them. None leaves
    /// them up. Empty gutters take them down.
    pub frames: Option<FrameStrip>,
}

/// The lines round the panes: the gutters, the focused pane, and
/// the edges those lines run to.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameStrip {
    /// The gutters between the panes. Empty takes the lines down.
    pub gutters: Vec<Rect>,
    /// The focused pane, when one is. None draws no border.
    pub focused: Option<Rect>,
    /// The space the panes share.
    pub room: Rect,
    /// Where a border at the room's edge runs out to.
    pub outer: Rect,
}

/// One pane: which one, its cells, and where it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct PaneStrip {
    /// Which pane.
    pub id: u64,
    /// The cells, the cursor, and the headings.
    pub grid: TerminalGrid,
    /// Where the grid is drawn, and how.
    pub view: PaneView,
}

/// The sidebar card, and where its top left corner was asked to sit.
#[derive(Debug, Clone, PartialEq)]
pub struct CardStrip {
    /// What the card says.
    pub card: SidebarCard,
    /// The left edge it was asked for, in pixels.
    pub left: f32,
    /// The top edge it was asked for, in pixels.
    pub top: f32,
}

/// The find bar: the text being searched for, and where among the
/// matches the view is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindStrip {
    /// The text being searched for.
    pub query: String,
    /// Which match is in front, counting from one. None when there
    /// is no match in front.
    pub position: Option<usize>,
    /// How many matches there are.
    pub total: usize,
}

/// The title bar: how tall the strip is, and where its panel button
/// starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TitlebarStrip {
    /// The strip's height, in pixels. No height takes it down.
    pub height: f32,
    /// The panel button's left edge, in pixels.
    pub toggle_x: f32,
}

/// The dialog: what it asks, and the button under the pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialogStrip {
    /// What it asks.
    pub dialog: Dialog,
    /// The button under the pointer, if one is.
    pub hover: Option<DialogHit>,
}

/// The notice: the line it shows, and how that line should read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeStrip {
    /// The line.
    pub text: String,
    /// A warning or a plain fact.
    pub tone: NoticeTone,
}

/// One changes column: which surface, what it shows, and where it sits.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangesStrip {
    /// The surface this column belongs to.
    pub id: u64,
    /// The rows on screen, the title, and the scroll.
    pub view: ChangesView,
    /// Where the column sits, in window pixels.
    pub rect: Rect,
    /// The diff's colors, and what the pointer is over.
    pub look: ChangesLook,
}

/// The sidebar: its rows, which are marked, and how the panel looks.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarStrip {
    /// The rows, top to bottom.
    pub list: SidebarList,
    /// The row in front. An index past the list marks no row.
    pub focused: usize,
    /// The row under the pointer, if one is.
    pub hovered: Option<usize>,
    /// The panel's width, where it starts, and how far its words show.
    pub look: SidebarLook,
}

/// The palette, the shortcut sheet, or a menu let down from a point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayStrip {
    /// What the panel shows.
    pub panel: OverlayPanel,
    /// The row under the pointer, so the panel can mark it.
    pub hover: Option<usize>,
}

/// The settings page: what it shows, where it sits, and what is marked.
#[derive(Debug, Clone, PartialEq)]
pub struct PageStrip {
    /// The sections, the rows, and which row the keyboard is on.
    pub view: PageView,
    /// Where the page sits, in window pixels.
    pub area: Rect,
    /// What the pointer is over, so the page can mark it. Nothing
    /// when the pointer is over the page itself, or off the page.
    pub hover: Option<PageHit>,
}

/// The footer strip: its words, where it sits, and its colors.
#[derive(Debug, Clone, PartialEq)]
pub struct FooterStrip {
    /// What the chips say.
    pub view: FooterView,
    /// Where the strip sits, in window pixels.
    pub at: Rect,
    /// The chips' colors.
    pub look: FooterLook,
}
