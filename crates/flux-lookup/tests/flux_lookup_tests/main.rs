// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod entries;
mod folders;
mod helpers;
mod history;
mod lookups;
mod questions;
mod seam;
mod wrong_files;
