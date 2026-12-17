//! Scenes of a block under the pointer: its dots (`⋮`) in the last
//! cell of its first header row, as the terminal hands them over
//! (after its label, which leaves two cells free; over a full row;
//! over a wide character, made plain), on the header that sticks to
//! the top, and the block's menu let down from them.

use crate::scenes::overlay::section;
use crate::scenes::panes::{cell, grid_in, sticky, view, write, write_wide};
use crate::stage::{Camera, Stage};
use flux_renderer::{OverlayPanel, Renderer};
use flux_types::{CellData, CellFlags, Color, ResolvedTheme, TerminalGrid, num};

/// The dots' character.
const DOTS: char = '⋮';

/// The pane's top left corner, in points.
const ORIGIN: (f32, f32) = (8.0, 42.0);

/// How a block's first header row is drawn: its tint, its label's
/// colour and flags.
struct Header {
    tint: Color,
    label: (Color, CellFlags),
}

fn header(failed: bool) -> Header {
    let theme = ResolvedTheme::default();
    if failed {
        Header {
            tint: theme.block_failed,
            label: (theme.ansi(1), CellFlags::BOLD),
        }
    } else {
        Header {
            tint: theme.block_header,
            label: (theme.ansi(8), CellFlags::empty()),
        }
    }
}

/// A block on `row` of `grid`: its header row tinted, `$ ` and the
/// bold `command`, `label` ending three cells from the edge, then one
/// row of `output`.
fn block(grid: &mut TerminalGrid, row: usize, (command, label): (&str, &str), failed: bool) {
    let header = header(failed);
    let tinted = CellData {
        bg: header.tint,
        ..cell(CellFlags::empty())
    };
    write(grid, (row, 0), &" ".repeat(grid.cols), tinted);
    write(grid, (row, 0), "$ ", tinted);
    let bold = CellData {
        flags: CellFlags::BOLD,
        ..tinted
    };
    write(grid, (row, 2), command, bold);
    let (fg, flags) = header.label;
    let label_cell = CellData {
        fg,
        flags,
        ..tinted
    };
    let width = label.chars().count();
    write(grid, (row, grid.cols - 3 - width), label, label_cell);
    write(
        grid,
        (row + 1, 0),
        "output of the block",
        cell(CellFlags::empty()),
    );
}

/// The dots in the last cell of `row`, a plain cell on the header's
/// tint.
fn dots(grid: &mut TerminalGrid, row: usize, failed: bool) {
    let col = grid.cols - 1;
    let theme = ResolvedTheme::default();
    let plain = CellData {
        character: DOTS,
        fg: theme.foreground,
        bg: header(failed).tint,
        flags: CellFlags::empty(),
    };
    grid.set(row, col, plain);
}

/// A pane of two blocks, the second hovered: `failed` says how it
/// ended.
fn hovered(renderer: &Renderer, stage: Stage, failed: bool) -> TerminalGrid {
    let mut grid = grid_in(renderer, stage, (420.0, 160.0));
    block(&mut grid, 0, ("ls", "12ms"), false);
    let label = if failed { "✘ 1 · 0.3s" } else { "1.2s" };
    block(&mut grid, 2, ("cargo build", label), failed);
    dots(&mut grid, 2, failed);
    grid
}

/// The pane of [`hovered`], the second block's first row full to its
/// last cell, its last character a wide one whose second half the
/// dots took (as the terminal hands it: both halves plain, the first
/// blank).
fn hovered_full(renderer: &Renderer, stage: Stage, wide: bool) -> TerminalGrid {
    let mut grid = hovered(renderer, stage, false);
    let tinted = CellData {
        bg: header(false).tint,
        flags: CellFlags::BOLD,
        ..cell(CellFlags::empty())
    };
    let cols = grid.cols;
    write(&mut grid, (2, 2), &"x".repeat(cols - 2), tinted);
    if wide {
        write_wide(&mut grid, (2, cols - 4), "日", tinted);
        write(&mut grid, (2, cols - 2), " ", tinted);
    }
    dots(&mut grid, 2, false);
    grid
}

fn show(renderer: &mut Renderer, stage: Stage, grid: &TerminalGrid) {
    renderer.set_pane_grid(
        1,
        grid,
        view([stage.px(ORIGIN.0), stage.px(ORIGIN.1)], false, false),
    );
}

/// The foot of the dots on `row` of a pane `cols` wide: where the
/// block's menu hangs from.
fn foot_of_dots(renderer: &Renderer, stage: Stage, row: usize, cols: usize) -> (u32, u32) {
    let cell = renderer.cell_metrics();
    let x = stage.px(ORIGIN.0) + num::f32_from_usize(cols - 1) * cell.width;
    let y = stage.px(ORIGIN.1) + num::f32_from_usize(row + 1) * cell.height;
    (num::u32_from_f32(x), num::u32_from_f32(y))
}

/// The block's menu of every row, the first lit, hung from `at`.
fn block_menu(at: (u32, u32)) -> OverlayPanel {
    OverlayPanel {
        sections: vec![section(
            None,
            &[
                ("Copy", ""),
                ("Copy command", ""),
                ("Copy output", ""),
                ("Copy folder", ""),
                ("Copy git branch", "main"),
                ("Run again", ""),
            ],
        )],
        selected: Some(0),
        columns: 1,
        clear_backdrop: true,
        menu_at: Some(at),
        ..OverlayPanel::default()
    }
}

/// A hovered block with its dots, after a label of success and of
/// failure; over a full row and over a wide character; on the header
/// that sticks to the top; the block's menu let down from them.
pub(crate) fn block_dots_scenes(camera: &mut Camera) {
    for (name, failed) in [("block-dots", false), ("block-dots-failed", true)] {
        camera.shot(name, |renderer, stage| {
            let grid = hovered(renderer, stage, failed);
            show(renderer, stage, &grid);
        });
    }
    for (name, wide) in [("block-dots-full-row", false), ("block-dots-wide", true)] {
        camera.shot(name, |renderer, stage| {
            let grid = hovered_full(renderer, stage, wide);
            show(renderer, stage, &grid);
        });
    }
    camera.shot("block-dots-sticky", |renderer, stage| {
        let mut grid = grid_in(renderer, stage, (420.0, 160.0));
        for row in 0..grid.rows {
            write(
                &mut grid,
                (row, 0),
                &format!("line {row}"),
                cell(CellFlags::empty()),
            );
        }
        let mut bar = sticky("cargo test --workspace", false, true);
        bar.dots = true;
        grid.sticky_header = Some(bar);
        show(renderer, stage, &grid);
    });
    camera.shot("block-dots-menu", |renderer, stage| {
        let grid = hovered(renderer, stage, false);
        show(renderer, stage, &grid);
        let at = foot_of_dots(renderer, stage, 2, grid.cols);
        renderer.set_overlay(Some(&block_menu(at)));
    });
}
