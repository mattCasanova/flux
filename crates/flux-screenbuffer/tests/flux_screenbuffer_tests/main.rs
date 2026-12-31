// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod above;
mod asked;
mod clears;
mod colors;
mod cursor;
mod draws_in_place;
mod feed;
mod helpers;
mod history;
mod laid;
mod lift;
mod lift_above_prompt;
mod lift_at_mark;
mod lift_at_mark_and_waiting;
mod lift_at_mark_generated;
mod lifting;
mod log;
mod modes;
mod order;
mod osc;
mod prompt;
mod replies;
mod rows;
mod rows_left;
mod rows_wait;
mod seam;
mod taken_above;
mod tape;
mod titles;
mod vim;
mod wraps;
