// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod colors;
mod generated;
mod helpers;
mod library;
mod marks;
mod scrollback;
mod scrolling;
mod terminal;
