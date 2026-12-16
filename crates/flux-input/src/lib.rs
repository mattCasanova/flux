//! Input editor, history, and completion for Flux.
//!
//! The per-pane input box at the bottom of each terminal:
//!
//! - [`InputEditor`] — text buffer, cursor, undo/redo
//! - [history] — command history recall
//! - [autocomplete] — path completion candidates
//! - [highlight] — a command line split into parts to color
//!
//! Shortcuts live in `flux-app` (`keys.rs`), not here.

pub mod autocomplete;
mod editor;
pub mod highlight;
pub mod history;
#[cfg(test)]
mod test_log;

pub use autocomplete::{Autocomplete, CandidateKind, Token};
pub use editor::InputEditor;
pub use history::CommandHistory;
