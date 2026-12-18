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

pub use autocomplete::{Autocomplete, Candidate, CandidateKind, Token, TriggerError, Wants};
pub use editor::InputEditor;
pub use history::CommandHistory;
