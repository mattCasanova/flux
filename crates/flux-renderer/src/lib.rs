//! GPU rendering for the Flux terminal emulator.
//!
//! ALL wgpu code lives in this crate. Nothing outside flux-renderer
//! imports wgpu. Other crates interact through [`flux_types`] data
//! structures only.

mod atlas;
mod capture;
mod core;
mod glyph;
mod output;
mod renderer;
mod scrollbar;
mod ui;

pub use atlas::{GlyphStyle, Icon, TerminalFont};
pub use capture::Frame;
pub use output::{HeadingLook, PaneView};
pub use renderer::{AltBgPolicy, CellMetrics, CursorStyle, FrameHit, FrameSide, Renderer};
pub use ui::card::{CardLine, CardTone, SidebarCard};
pub use ui::changes::{ChangeMark, ChangesHit, ChangesLook, ChangesView, ColumnRow, LineKind};
pub use ui::dialog::{Dialog, DialogHit};
pub use ui::footer::{Chip, ChipKind, FooterLook, FooterView};
pub use ui::history::{HistoryHit, HistoryPanel, HistoryRow, KeyHint};
pub use ui::input_bar::{
    BarMeasure, InputBar, InputBarHit, InputPaint, PREFIX_CHARS as INPUT_PREFIX_COLS,
};
pub use ui::kit::controls::Control;
pub use ui::overlay::{OverlayHit, OverlayPanel, OverlayRow, OverlaySection};
pub use ui::page::{PageHit, PageRow, PageView, RowPart};
pub use ui::popup::AutocompleteHit;
pub use ui::sidebar::{
    GroupRow, NameField, SidebarEntry, SidebarHit, SidebarList, SidebarLook, SidebarRow, Sweep,
    TabStatus,
};
pub use ui::{MenuDetail, MenuSide, MenuStrip, NoticeTone, PopupKind};
