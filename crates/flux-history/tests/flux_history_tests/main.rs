// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod bash_file;
mod fish_file;
mod helpers;
mod merge;
mod new_in;
mod own_file;
mod places;
mod seam;
mod search;
mod zsh_file;
