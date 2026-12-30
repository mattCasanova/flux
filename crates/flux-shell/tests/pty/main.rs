// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

// Every test here starts a real zsh on a real PTY, with none of the
// person's own files: a made-up home, an environment that holds only
// what the test sets, and no history file. The files in `/etc` are
// the system's, and zsh reads those itself. Where no PTY opens they
// are skipped (`flux-testpty`). Those in `fish.rs` start a real fish
// the same way, and are skipped too where the machine has none.

mod bash;
mod blocks;
mod commands;
mod fish;
mod hand_back;
mod header;
mod hooks;
mod input_box;
mod leaks;
mod names;
mod nested;
mod running;
mod screens;
mod startup;
mod submit;
mod titles;
mod widths;
