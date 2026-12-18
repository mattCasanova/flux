//! Drives a whole `App` with no window: a headless renderer, fake
//! shells, and key and mouse input fed straight to the same entry
//! points `window_event` uses.
//!
//! This is where "what happens when I press X" is tested — routing
//! between the input box, the shell and overlays; the modal rules;
//! sidebar clicks; close confirmations.
//!
//! The renderer needs a GPU. Where there is none (a sandbox, a CI
//! runner without a driver) each test prints `SKIPPED` and passes;
//! `FLUX_REQUIRE_GPU=1` turns that into a failure, as for the
//! renderer's pixel tests.

mod access;
mod actions;
mod block_copies;
mod block_gone;
mod block_hover;
mod block_menu;
mod block_press;
mod blocks;
mod camera;
mod cards;
mod changes_column;
mod clear_pane;
mod clipboard;
mod clipboard_flood;
mod completion;
mod completion_list;
mod completion_place;
mod config_reload;
mod digits;
mod divider_drag;
mod divider_ends;
mod divider_frames;
mod divider_hits;
mod divider_pointer;
mod divider_sidebar;
mod fake_git;
mod file_drop;
mod first_scroll;
mod footer;
mod ghost;
mod git;
mod group_box;
mod group_rows;
mod group_session;
mod groups;
mod guarded_press;
mod heading_git;
mod history;
mod history_panel;
mod input_gap;
mod least_width;
mod links;
mod live_settings;
mod menu_bar;
mod menus;
mod missing_font;
mod mouse;
mod mouse_reports;
mod naming;
mod naming_mouse;
mod naming_press;
mod naming_rows;
mod naming_shown;
mod notices;
mod overlays;
mod paste_files;
mod plain_shell;
mod plus;
mod plus_around;
mod plus_guard;
mod prompt;
mod quit;
mod quit_ends;
mod rail;
mod rerun;
mod rerun_ways;
mod scratch;
mod scrollback;
mod session;
mod settings_colors;
mod settings_edit;
mod settings_numbers;
mod settings_tab;
mod shared;
mod shells;
mod sidebar;
mod sidebar_hits;
mod sidebar_resize;
mod still_pointer;
mod surfaces;
mod tab_move_keys;
mod tab_moves;
mod tabs_and_panes;
mod test_app;
mod theme_picker;
mod themes;
mod zoom;
