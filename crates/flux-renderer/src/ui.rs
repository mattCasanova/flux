//! Flux-owned UI elements — everything drawn on top of the terminal
//! output that isn't shell content. Each submodule adds an
//! `impl Renderer` block with methods for a specific UI element.

pub mod controls;
pub mod input_bar;
mod kit;
pub mod overlay;
pub mod page;
mod popup;
pub mod sidebar;
mod text;
mod titlebar;

pub use popup::{NoticeTone, PopupKind};
