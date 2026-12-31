// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod batches;
mod block_text;
mod blocks;
mod box_rest;
mod clear;
mod clipboard;
mod colors;
mod facts;
mod flood;
mod generated;
mod generated_marks;
mod helpers;
mod input_box;
mod library;
mod marks;
mod marks_view;
mod notices;
mod picked;
mod progress;
mod read_or_not;
mod replies;
mod room;
mod scrollback;
mod scrolling;
mod selecting;
mod started;
mod status;
mod strips;
mod terminal;
mod titles;
