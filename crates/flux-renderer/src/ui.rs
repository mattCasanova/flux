//! Flux-owned UI elements — everything drawn on top of the terminal
//! output that isn't shell content.
//!
//! `kit` is what they are built from: a canvas, shapes, text, icons,
//! controls, and one file of sizes. The screens set in the UI font
//! (overlay, page, sidebar, card, notice, titlebar) draw through it and
//! nothing else. The history panel and the completion menu are built
//! from it too, with commands and names in the terminal's font. The
//! input bar and the find bar sit on the terminal's own grid and font. Each screen adds an
//! `impl Renderer` block with the methods the app calls.

pub(crate) mod card;
pub(crate) mod changes;
mod completion;
pub(crate) mod dialog;
pub(crate) mod find_bar;
pub(crate) mod footer;
pub(crate) mod history;
pub(crate) mod input_bar;
pub(crate) mod kit;
pub(crate) mod notice;
pub(crate) mod overlay;
pub(crate) mod page;
pub(crate) mod popup;
pub(crate) mod sidebar;
pub(crate) mod titlebar;

pub use completion::{CompletionMenu, MenuDetail, MenuSide, PopupKind};
pub use notice::NoticeTone;
