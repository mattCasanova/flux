// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod edit;
mod error;
mod indexed;
mod parse;
mod theme;
mod themes;
