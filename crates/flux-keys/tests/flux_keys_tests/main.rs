// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod action;
mod alt;
mod chord;
mod find;
mod key_bytes;
mod keyboard_report;
mod keymap;
mod menu;
mod mouse_report;
mod paste;
