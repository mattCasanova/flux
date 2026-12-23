// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod above;
mod clears;
mod colors;
mod cursor;
mod feed;
mod helpers;
mod history;
mod lift;
mod lifting;
mod log;
mod modes;
mod order;
mod osc;
mod replies;
mod rows;
mod rows_wait;
mod seam;
mod vim;
mod wraps;
