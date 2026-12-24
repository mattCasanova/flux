// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod append;
mod create;
mod error;
mod format;
mod private;
mod read;
mod write;
mod write_error;
mod writer;
