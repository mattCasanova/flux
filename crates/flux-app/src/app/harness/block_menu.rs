//! A block's menu: its dots under the pointer, and what a press on
//! them opens, for five kinds of block and one with nothing to offer.
//! Also the harness's helpers for blocks and their menus, which the
//! other `block_*` files use. Each test names the wrong build it
//! fails on.

use flux_types::num;

use crate::app::{MenuAnchor, PopupState};

use super::rerun::submit;
use super::rerun_ways::{header_center, rows};
use super::scratch::Scratch;
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

/// Shell `index` echoes `line`, prints `output` a row each, and draws
/// a new prompt.
pub(super) fn shell_prints(t: &mut TestApp, index: usize, line: &str, output: &[&str]) {
    t.feed(index, format!("{line}\r\n").as_bytes());
    t.feed(index, RUNNING);
    for row in output {
        t.feed(index, format!("{row}\r\n").as_bytes());
    }
    t.feed(index, &finished(0));
    t.feed(index, PROMPT);
}

/// `line` submitted in the focused pane, whose shell is `index`, and
/// run there, printing `output`.
pub(super) fn ran(t: &mut TestApp, index: usize, line: &str, output: &[&str]) {
    submit(t, line);
    shell_prints(t, index, line, output);
}

/// A folder with a git repository on branch `branch` in it, under a
/// scratch folder of the test's own.
pub(super) fn repo(scratch: &Scratch, name: &str, branch: &str) -> std::path::PathBuf {
    let folder = scratch.folder(name);
    let git = folder.join(".git");
    std::fs::create_dir_all(&git).unwrap();
    std::fs::write(git.join("HEAD"), format!("ref: refs/heads/{branch}\n")).unwrap();
    folder
}

impl TestApp {
    /// The row of the focused pane's view that starts with `start`.
    pub(super) fn row_of(&mut self, start: &str) -> usize {
        let view = rows(self);
        view.iter()
            .position(|row| row.starts_with(start))
            .unwrap_or_else(|| panic!("no row starts with {start:?}: {view:#?}"))
    }

    /// Pane `index` of the tab in front, in its tree's order: its id
    /// and where it is drawn.
    pub(super) fn pane_place(&self, index: usize) -> (u64, flux_types::Rect) {
        let panes = self.app.term.mux.focused_tab().unwrap().root.panes();
        (panes[index].id, panes[index].viewport)
    }

    /// The middle of cell (`row`, `col`) of pane `id`, found as
    /// [`Self::cell_center`] finds one of the focused pane's.
    pub(super) fn cell_center_in(&self, id: u64, row: usize, col: usize) -> (f64, f64) {
        let metrics = self.app.view.renderer.as_ref().unwrap().cell_metrics();
        let (_, viewport) = (0..self.panes())
            .map(|index| self.pane_place(index))
            .find(|(pane, _)| *pane == id)
            .expect("the pane is in the tab in front");
        let inset = self
            .app
            .term
            .mux
            .focused_tab()
            .unwrap()
            .root
            .panes()
            .into_iter()
            .find(|pane| pane.id == id)
            .expect("the pane is in the tab in front")
            .grid_inset;
        let x = f64::from(viewport.x + (num::f32_from_usize(col) + 0.5) * metrics.width);
        let rows = num::usize_from_f32(viewport.height / metrics.height);
        let y = (0..rows)
            .map(|i| {
                f64::from(viewport.y + inset + (num::f32_from_usize(i) + 0.5) * metrics.height)
            })
            .find(|&y| {
                let at = winit::dpi::PhysicalPosition::new(x, y);
                self.app
                    .pixel_to_cell_in(id, at)
                    .is_some_and(|cell| cell.row == row && cell.col == col)
            })
            .unwrap_or_else(|| panic!("cell ({row}, {col}) of pane {id} is not on screen"));
        (x, y)
    }

    /// The pointer onto the header of `line`'s block.
    pub(super) fn hover_block(&mut self, line: &str) {
        let (x, y) = header_center(self, line);
        self.move_to(x, y);
    }

    /// Where the focused pane's snapshot painted the dots: (row,
    /// column, on the bar that sticks to the top).
    pub(super) fn dots(&self) -> Option<(usize, usize, bool)> {
        let dots = self.app.term.terminal().unwrap().dots()?;
        Some((dots.row, dots.col, dots.on_bar))
    }

    /// The middle of the dots as painted in the focused pane, found
    /// from the cell the snapshot painted them in: on the grid, as
    /// `pixel_to_cell` places that cell; on the bar, its top row.
    pub(super) fn dots_center(&self) -> (f64, f64) {
        let (row, col, on_bar) = self.dots().expect("the dots are painted");
        if !on_bar {
            return self.cell_center(row, col);
        }
        let metrics = self.app.view.renderer.as_ref().unwrap().cell_metrics();
        let pane = self.app.term.mux.focused_pane().unwrap();
        let viewport = pane.viewport;
        (
            f64::from(viewport.x + (num::f32_from_usize(col) + 0.5) * metrics.width),
            f64::from(viewport.y + pane.grid_inset + metrics.height * 0.5),
        )
    }

    /// Press and let go on the dots of `line`'s block, the pointer
    /// brought onto its header first.
    pub(super) fn press_dots(&mut self, line: &str) {
        self.hover_block(line);
        let (x, y) = self.dots_center();
        self.click(x, y);
    }

    /// The labels of the open menu's rows.
    pub(super) fn menu_labels(&self) -> Vec<String> {
        self.menu_rows()
            .into_iter()
            .map(|(label, _)| label)
            .collect()
    }

    /// Pick the open menu's row called `label` with the pointer, the
    /// click guard of the press that opened it run out first.
    pub(super) fn pick(&mut self, label: &str) {
        let labels = self.menu_labels();
        let index = labels
            .iter()
            .position(|row| row == label)
            .unwrap_or_else(|| panic!("no row {label:?} in {labels:?}"));
        self.past_a_double_click();
        let renderer = self.app.view.renderer.as_ref().unwrap();
        let (x, y) = renderer
            .overlay_row_center(index)
            .expect("the row is drawn");
        self.click(f64::from(x), f64::from(y));
    }

    /// Whether a block's menu is open, and from what: its dots or a
    /// right press.
    pub(super) fn block_menu(&self) -> Option<&'static str> {
        match self.menu_anchor()? {
            MenuAnchor::Dots(_) => Some("dots"),
            MenuAnchor::Point { .. } => Some("point"),
            MenuAnchor::Plus => None,
        }
    }

    /// Whether any popup is up.
    pub(super) fn popup_up(&self) -> bool {
        !matches!(self.app.overlays.popup, PopupState::Hidden)
    }
}

/// The rows a dots press opens, for: a kept line with no folder known;
/// a block with no output; a command typed straight to the shell
/// (nothing kept: the command as the header shows it, nothing to run);
/// a kept line run in a repository (every row, the branch's name on its
/// right); a block still running (its output so far). No row shows a
/// chord. Wrong builds: a row offered for what the block lacks; a chord
/// as a hint; the branch not shown.
#[test]
fn a_press_on_the_dots_opens_the_rows_the_block_has() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "ls", &["a"]);
    ran(&mut t, 0, "true", &[]);
    shell_prints(&mut t, 0, "typed", &["by hand"]);
    let scratch = Scratch::new("block-menu-rows");
    t.cd(0, &repo(&scratch, "work", "topic"));
    ran(&mut t, 0, "echo kept", &["kept"]);
    submit(&mut t, "make");
    t.feed(0, b"make\r\n");
    t.feed(0, RUNNING);
    t.feed(0, b"building\r\n");
    let mut menus = Vec::new();
    for line in ["ls", "true", "typed", "echo kept", "make"] {
        t.press_dots(line);
        menus.push(t.menu_rows());
        t.key(winit::keyboard::NamedKey::Escape);
    }
    let all = |hint: &str| {
        [
            ("Copy", ""),
            ("Copy command", ""),
            ("Copy output", ""),
            ("Copy folder", ""),
            ("Copy git branch", hint),
            ("Run again", ""),
        ]
        .map(|(label, hint)| (label.to_string(), hint.to_string()))
        .to_vec()
    };
    let labels = |menu: &[(String, String)]| -> Vec<String> {
        menu.iter().map(|(label, _)| label.clone()).collect()
    };
    assert_eq!(
        menus[..3]
            .iter()
            .map(|menu| labels(menu))
            .collect::<Vec<_>>(),
        [
            &["Copy", "Copy command", "Copy output", "Run again"][..],
            &["Copy", "Copy command", "Run again"],
            &["Copy", "Copy command", "Copy output"],
        ]
    );
    assert_eq!(menus[3..], [all("topic"), all("topic")]);
    let hints: Vec<&String> = menus[..3].iter().flatten().map(|(_, hint)| hint).collect();
    assert!(hints.iter().all(|hint| hint.is_empty()), "{hints:?}");
}

/// A block that has nothing to offer (Enter on an empty line: no
/// command, no output) shows no dots and opens nothing, by its dots'
/// cell or a right press. Wrong builds: dots on every block; a menu of
/// no rows.
#[test]
fn a_block_with_nothing_to_offer_shows_no_dots_and_opens_nothing() {
    let Some(mut t) = TestApp::new() else { return };
    t.feed(0, b"\r\n");
    t.feed(0, RUNNING);
    t.feed(0, &finished(0));
    t.feed(0, PROMPT);
    let row = t.row_of("$ ");
    let cols = t.app.term.terminal().unwrap().cols();
    let (x, y) = t.cell_center(row, 2);
    t.move_to(x, y);
    let dots = t.dots();
    let (x, y) = t.cell_center(row, cols - 1);
    t.click(x, y);
    t.right_click(x, y);
    assert_eq!((dots, t.popup_up(), t.copied()), (None, false, vec![]));
}

/// The dots are painted on the hovered block's first row, in the last
/// cell, with the pointer on its output; the menu they open hangs from
/// their foot: the panel handed to the renderer is let down from the
/// dots' cell's lower left corner. Wrong builds: the dots on the
/// output row; the menu hung from the pointer.
#[test]
fn the_menu_hangs_from_the_foot_of_the_dots() {
    let Some(mut t) = TestApp::new() else { return };
    ran(&mut t, 0, "echo one", &["one", "two"]);
    let header = t.row_of("$ echo one");
    let (x, y) = t.cell_center(header + 1, 3);
    t.move_to(x, y);
    let cols = t.app.term.terminal().unwrap().cols();
    assert_eq!(t.dots(), Some((header, cols - 1, false)));
    let (x, y) = t.dots_center();
    t.click(x, y);
    let metrics = t.app.view.renderer.as_ref().unwrap().cell_metrics();
    let corner = (
        x - f64::from(metrics.width) * 0.5,
        y + f64::from(metrics.height) * 0.5,
    );
    let PopupState::Menu(open) = &t.app.overlays.popup else {
        panic!("no menu opened");
    };
    let at = t.app.menu_panel(open).and_then(|panel| panel.menu_at);
    let (left, top) = at.expect("the menu hangs from a point");
    assert_eq!(t.block_menu(), Some("dots"));
    assert!(
        (f64::from(left) - corner.0).abs() <= 1.0 && (f64::from(top) - corner.1).abs() <= 1.0,
        "hung from {:?}, the dots' corner at {corner:?}",
        (left, top)
    );
}
