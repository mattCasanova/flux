// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod after;
mod branches;
mod caret;
mod fits;
mod helpers;
mod looks;
mod names;
mod seam;
mod shells;
mod taken;
