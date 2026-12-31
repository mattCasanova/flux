// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

mod bar;
mod block_spot;
mod box_keys;
mod box_rows;
mod box_walk;
mod cursor;
mod foot;
mod helpers;
mod hit;
mod input_box;
mod main_area;
mod menu;
mod menu_keys;
mod over;
mod padding;
mod pane;
mod picked;
mod root;
mod rows;
mod scroll_bar;
mod seam;
mod settings_page;
mod sidebar;
mod sidebar_draw;
mod sidebar_rail;
mod sidebar_slide;
mod stuck;
mod tab_card;
mod tab_search;
mod text_field;
mod text_field_composing;
mod text_field_draw;
