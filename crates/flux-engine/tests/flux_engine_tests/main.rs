// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod composing;
mod drive;
mod engine;
mod fakes;
mod gaps;
mod menu;
mod notices;
mod padding;
mod panes;
mod quitting;
mod saved;
mod search;
mod shells;
mod shells_walk;
mod sidebar;
mod sidebar_edge;
mod start;
mod tabs;
mod terminals;
mod window;
mod woken;
