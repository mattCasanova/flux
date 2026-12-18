//! Pixel tests against a headless renderer: draw real frames on the
//! GPU, read them back, assert on what is actually on screen.
//!
//! These need a GPU. Where a headless renderer cannot be built (a
//! sandbox, a CI runner without a driver) each test prints `SKIPPED`
//! with the reason and passes; set `FLUX_REQUIRE_GPU=1` to turn that
//! into a failure. CI sets it on the macOS job.

/// The tests, a file for each thing drawn; `pixels` is what they share.
mod looks;

mod capture {
    mod cells;
    mod changes;
    mod changes_drawn;
    mod changes_order;
    mod changes_room;
    mod changes_steady;
    mod emoji;
    mod font;
    mod footer;
    mod frame;
    mod heading;
    mod input;
    mod lines;
    mod menu;
    mod naming;
    mod notice;
    mod overlay;
    mod overlay_text;
    mod page;
    mod panes;
    mod pixels;
    mod ruled;
    mod scrollbar;
    mod sidebar;
    mod sidebar_groups;
    mod strike;
    mod titlebar;
    mod wide_text;
}
