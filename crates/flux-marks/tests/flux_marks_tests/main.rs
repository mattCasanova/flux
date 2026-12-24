// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod damaged;
mod escaped;
mod generated;
mod helpers;
mod hidden;
mod marks;
mod seam;
mod unsigned;
mod wrong;
