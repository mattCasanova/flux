//! GPU rendering for the Flux terminal emulator.
//!
//! ALL wgpu code lives in this crate. Nothing outside flux-renderer
//! imports wgpu. Other crates interact through [flux_types] data
//! structures only.

mod atlas;
mod capture;
mod core;
mod glyph;
mod output;
mod renderer;
mod scrollbar;
mod selection;
mod ui;

pub use atlas::GlyphStyle;
pub use capture::Frame;
pub use output::PaneView;
pub use renderer::{AltBgPolicy, CellMetrics, Renderer};
pub use ui::PopupKind;
pub use ui::input_bar::{InputBar, PREFIX_CHARS as INPUT_PREFIX_COLS};
pub use ui::overlay::{OverlayPanel, OverlayRow, OverlaySection};
pub use ui::sidebar::{SIDEBAR_TOP_PAD, SidebarEntry, TabStatus};
