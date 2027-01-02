// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod error;
mod layout;
mod mux;
mod others;
mod pane;
mod seam;
mod zoom;
