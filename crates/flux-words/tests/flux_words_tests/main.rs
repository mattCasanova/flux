// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod caret;
mod helpers;
mod names;
mod roles;
mod seam;
mod shells;
mod tokens;
