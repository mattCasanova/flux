// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod action;
mod chord;
mod key_bytes;
mod keymap;
mod menu;
