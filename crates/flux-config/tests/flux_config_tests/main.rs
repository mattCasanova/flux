// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod cursor;
mod folder;
mod footer;
mod option_as_alt;
mod read;
mod scrollback;
mod shell_and_box;
mod table;
mod ui;
mod window_place;
mod write;
