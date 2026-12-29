// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod block_text;
mod blocks;
mod column;
mod helpers;
mod join;
mod lifted;
mod picking;
mod scrollback;
mod seam;
mod strips;
mod stuck;
mod waiting;
mod wrap;
