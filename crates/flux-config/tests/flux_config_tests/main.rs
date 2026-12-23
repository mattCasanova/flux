// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod cursor;
mod folder;
mod option_as_alt;
mod read;
mod table;
mod write;
