// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod box_handover;
mod box_pane;
mod box_walk;
mod branches;
mod colors;
mod composing;
mod cursor;
mod dice;
mod drive;
mod engine;
mod fakes;
mod focus_reports;
mod folders;
mod gaps;
mod headers;
mod input_box;
mod keyboard;
mod menu;
mod no_shell;
mod notices;
mod padding;
mod panes;
mod paste;
mod pixels;
mod quitting;
mod saved;
mod seam;
mod search;
mod shell_ends;
mod shell_news;
mod shells;
mod shells_walk;
mod sidebar;
mod sidebar_edge;
mod sidebar_rail;
mod sidebar_slide;
mod start;
mod tab_rows;
mod tabs;
mod terminals;
mod typing;
mod wheel;
mod window;
mod woken;
