//! Scene pictures: the renderer's own screens in fixed states, each
//! written as a PNG. A change that must not move a pixel is run
//! before and after, and the two folders compared byte for byte:
//!
//! ```sh
//! FLUX_SCENES_DIR=/tmp/before cargo test --release -p flux-renderer --test scenes
//! # ...change the drawing code...
//! FLUX_SCENES_DIR=/tmp/after cargo test --release -p flux-renderer --test scenes
//! diff -rq /tmp/before /tmp/after
//! ```
//!
//! What it covers: the sidebar, its plus and its card, the history
//! panel, the completion menu and its card, the find bar, the overlay
//! (sheets, palettes and the plus's menu), the dialog, a settings
//! page with each control, input bars, pane grids (styles, cursors,
//! headers, a block's dots and menu, wide, dim, hidden and struck
//! text, color emoji, the lines
//! on text at three line heights, the padding's color frame after
//! frame), pane frames, the changes column, the footer strip, and all
//! of them at once. It also writes, as text, the places the
//! app's pointer handling asks for.
//! What it does not: anything not on [`GROUPS`], text in fonts other
//! than Menlo and the system's, and what the app draws by calling
//! these in an order no scene uses. Identical pictures say the
//! scenes here did not change, no more.
//!
//! Without `FLUX_SCENES_DIR` the test returns at once. Each picture is
//! drawn by a renderer of its own (but for a film, whose frames are
//! one renderer's), so no scene depends on what another left in the
//! glyph cache, and each is drawn on every [`STAGES`] entry.

// Helpers here unwrap and index as tests do. Clippy lets code under
// `cfg(test)` do that, and does not take an integration test's
// helpers for such code unless the file says so.
#![cfg(test)]

/// The scenes, a file for each thing drawn.
mod scenes {
    pub(crate) mod blocks;
    pub(crate) mod card;
    pub(crate) mod cells;
    pub(crate) mod changes;
    pub(crate) mod changes_views;
    pub(crate) mod dialog;
    pub(crate) mod footer;
    pub(crate) mod frames;
    pub(crate) mod groups;
    pub(crate) mod history;
    pub(crate) mod in_turn;
    pub(crate) mod input;
    pub(crate) mod lines;
    pub(crate) mod menu;
    pub(crate) mod naming;
    pub(crate) mod overlay;
    pub(crate) mod padding_film;
    pub(crate) mod page;
    pub(crate) mod panes;
    pub(crate) mod places;
    pub(crate) mod sidebar;
    pub(crate) mod window;
}
mod looks;
mod stage;

use std::collections::HashSet;
use std::path::PathBuf;

use scenes::blocks::block_dots_scenes;
use scenes::card::card_scenes;
use scenes::cells::pane_cell_scenes;
use scenes::changes::changes_scenes;
use scenes::dialog::dialog_scenes;
use scenes::footer::footer_scenes;
use scenes::frames::{four_pane_scenes, frame_scenes};
use scenes::groups::group_scenes;
use scenes::history::history_scenes;
use scenes::in_turn::{
    cursor_on_cell_scenes, menu_and_find_scenes, overlay_marked_scenes, sidebar_again_scenes,
};
use scenes::input::input_bar_scenes;
use scenes::lines::{joined_scenes, text_line_scenes};
use scenes::menu::{find_bar_scenes, menu_detail_scenes, menu_scenes};
use scenes::naming::naming_scenes;
use scenes::overlay::{overlay_window_scenes, palette_scenes, plus_menu_scenes, sheet_scenes};
use scenes::padding_film::padding_vote_film;
use scenes::page::{control_scenes, page_scenes, stepper_typing_scenes};
use scenes::panes::{pane_cursor_scenes, pane_padding_scenes, pane_text_scenes};
use scenes::places::places_text;
use scenes::sidebar::{
    sidebar_plus_scenes, sidebar_rail_scenes, sidebar_scenes, sidebar_sweep_scenes,
};
use scenes::window::window_scenes;
use stage::{Camera, STAGES, Stage};

/// A group of scenes: what it shows, and the function that takes them.
type Group = (&'static str, fn(&mut Camera));

/// Every group of scenes. A new screen, or a new state of one, goes
/// on this list.
const GROUPS: [Group; 37] = [
    ("sidebar", sidebar_scenes),
    ("sidebar rail", sidebar_rail_scenes),
    ("sidebar plus", sidebar_plus_scenes),
    ("sidebar bars", sidebar_sweep_scenes),
    ("sidebar drawn again", sidebar_again_scenes),
    ("sidebar groups", group_scenes),
    ("sidebar names being typed", naming_scenes),
    ("card", card_scenes),
    ("history", history_scenes),
    ("menu", menu_scenes),
    ("menu detail", menu_detail_scenes),
    ("find bar", find_bar_scenes),
    ("menu and find bar in turn", menu_and_find_scenes),
    ("overlay sheets", sheet_scenes),
    ("overlay palettes", palette_scenes),
    ("overlay windows", overlay_window_scenes),
    ("overlay rows marked and replaced", overlay_marked_scenes),
    ("overlay menus", plus_menu_scenes),
    ("dialog", dialog_scenes),
    ("page", page_scenes),
    ("page controls", control_scenes),
    ("page stepper being typed", stepper_typing_scenes),
    ("input bars", input_bar_scenes),
    ("pane text", pane_text_scenes),
    ("pane cursors", pane_cursor_scenes),
    ("pane cursors on marked cells", cursor_on_cell_scenes),
    (
        "pane cells: wide, dim, hidden, struck, emoji",
        pane_cell_scenes,
    ),
    ("pane text lines at three line heights", text_line_scenes),
    ("pane cells of several code points", joined_scenes),
    ("pane colors", pane_padding_scenes),
    ("pane colors, frame after frame", padding_vote_film),
    ("pane frames", frame_scenes),
    ("pane frames, four panes", four_pane_scenes),
    ("blocks under the pointer", block_dots_scenes),
    ("window", window_scenes),
    ("changes column", changes_scenes),
    ("footer strip", footer_scenes),
];

/// How many pictures [`GROUPS`] takes on one stage. A scene added or
/// taken away changes this number by hand: a list that lost scenes
/// by accident does not pass.
const SCENES_PER_STAGE: usize = 317;

/// With `FLUX_SCENES_DIR` set, write every scene on every stage into
/// that folder. The stages are drawn side by side, each on a thread
/// of its own.
#[test]
fn scenes_are_written_when_asked() {
    let Some(dir) = std::env::var_os("FLUX_SCENES_DIR") else {
        return;
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::thread::scope(|scope| {
        for stage in STAGES {
            let dir = dir.clone();
            scope.spawn(move || take_every_scene(dir, stage));
        }
    });
}

/// Take every group's scenes on one stage, and write what cannot be
/// seen in a picture beside them.
fn take_every_scene(dir: PathBuf, stage: Stage) {
    let mut camera = Camera {
        dir,
        stage,
        taken: Vec::new(),
    };
    for (_, group) in GROUPS {
        group(&mut camera);
    }
    let names: HashSet<&String> = camera.taken.iter().collect();
    assert_eq!(
        names.len(),
        camera.taken.len(),
        "two scenes on {} have one name: the second overwrote the first",
        stage.name
    );
    assert_eq!(
        camera.taken.len(),
        SCENES_PER_STAGE,
        "the number of scenes on {} has changed: if that was meant, change SCENES_PER_STAGE",
        stage.name
    );
    let places = places_text(&camera);
    std::fs::write(
        camera.dir.join(format!("places@{}.txt", stage.name)),
        places,
    )
    .unwrap();
}
