//! Scenes of things drawn one after another: what the second leaves
//! of the first.

use super::menu::{MENU_CASES, detail, show_menu};
use super::overlay::{palette, sheet, sheet_sections};
use super::panes::{program_grid, sticky, styled_grid, view};
use super::sidebar::{look, tabs};
use crate::stage::{Camera, Stage};
use flux_renderer::{CursorStyle, PaneView, SidebarList, Sweep};
use flux_types::TerminalGrid;

/// The panel drawn, then drawn again another way: nothing of the
/// first is left, and a panel nearly open has no close button yet.
pub(crate) fn sidebar_again_scenes(camera: &mut Camera) {
    for (name, labels) in [("sidebar-nearly-open", 0.99), ("sidebar-just-open", 0.995)] {
        camera.shot(name, |renderer, stage| {
            let mut entries = tabs(6);
            entries[1].sweep = Some(Sweep::Sliding(0.4));
            entries[2].sweep = Some(Sweep::Filled(0.6));
            entries[2].hint = "⌘⇧99".into();
            let rows = SidebarList::of_tabs(entries);
            super::sidebar::show(
                renderer,
                &rows,
                1,
                Some(2),
                look(stage, 240.0, labels, true),
            );
        });
    }
    camera.shot("sidebar-then-no-tabs", |renderer, stage| {
        let shown = look(stage, 240.0, 1.0, true);
        super::sidebar::show(renderer, &SidebarList::of_tabs(tabs(6)), 1, Some(2), shown);
        super::sidebar::show(renderer, &SidebarList::of_tabs(Vec::new()), 0, None, shown);
    });
}

/// The menu and the find bar share a place in the paint order: each
/// takes the other down, and hiding leaves neither.
pub(crate) fn menu_and_find_scenes(camera: &mut Camera) {
    camera.shot("menu-then-find", |renderer, stage| {
        show_menu(renderer, stage, &MENU_CASES[2], None);
        renderer.set_search_bar("needle", Some(2), 9);
    });
    camera.shot("find-then-menu", |renderer, stage| {
        renderer.set_search_bar("needle", Some(2), 9);
        show_menu(renderer, stage, &MENU_CASES[2], None);
    });
    camera.shot("find-then-menu-then-hide", |renderer, stage| {
        renderer.set_search_bar("needle", Some(2), 9);
        show_menu(renderer, stage, &MENU_CASES[2], None);
        renderer.hide_autocomplete_popup();
    });
    camera.shot("detail-lit-off-list", |renderer, stage| {
        let about = detail("plans/", &["Directory"], Some("rwx------"));
        show_menu(renderer, stage, &MENU_CASES[3], Some(&about));
    });
}

/// Rows marked in panels that are not the plain palette: a sheet
/// with a selected row, a palette with headings in two columns; and
/// a panel replaced by another, or hidden.
pub(crate) fn overlay_marked_scenes(camera: &mut Camera) {
    let mut chosen = sheet(2);
    chosen.selected = Some(5);
    let mut headed = palette("s", 0, Some(6));
    headed.sections = sheet_sections();
    headed.columns = 2;
    let mut wide = palette("abc", 4, Some(3));
    wide.min_column_cells = 400;
    for (name, panel, hover) in [
        ("sheet-with-selected", chosen.clone(), None),
        ("sheet-with-selected-hovered", chosen, Some(2)),
        ("palette-headed", headed.clone(), Some(1)),
        ("palette-headed-hover-last", headed, Some(13)),
        ("palette-wider-than-the-window", wide, Some(0)),
    ] {
        camera.shot(name, |renderer, _| {
            renderer.set_overlay(Some(&panel));
            renderer.set_overlay_hover(hover);
            renderer.set_overlay_hover(hover);
        });
    }
    for (name, after) in [
        ("overlay-replaced", Some(sheet(2))),
        ("overlay-hidden", None),
    ] {
        camera.shot(name, |renderer, _| {
            renderer.set_overlay(Some(&palette("split", 5, Some(2))));
            renderer.set_overlay_hover(Some(3));
            renderer.set_overlay(after.as_ref());
        });
    }
}

/// Where the panes' grids start, under the titlebar and inside the
/// window's padding.
pub(super) fn pane_origin(stage: Stage) -> [f32; 2] {
    [stage.px(8.0), stage.px(42.0)]
}

/// The pane that decides the window's own color.
pub(super) const fn driving(origin: [f32; 2], main_screen: bool) -> PaneView {
    PaneView {
        origin,
        main_screen,
        show_cursor: true,
        drives_clear_color: true,
        headings: crate::looks::HEADINGS,
        edge: super::panes::NO_ROOM,
    }
}

/// The cursor on cells that are drawn in a way of their own: a wide
/// character and the cell after it, selected text, a search match,
/// an empty cell, the row under a block's header, and off the grid.
/// Each as the pane that decides the padding's color (which skips
/// cells of that color) and as one that does not.
pub(crate) fn cursor_on_cell_scenes(camera: &mut Camera) {
    for (name, cursor, how) in [
        ("cursor-on-wide", (4, 15), CursorStyle::Block),
        ("cursor-on-wide-right-half", (5, 15), CursorStyle::Block),
        ("cursor-on-wide-underline", (4, 15), CursorStyle::Underline),
        ("cursor-on-selection", (4, 8), CursorStyle::Block),
        (
            "cursor-on-selection-underline",
            (4, 8),
            CursorStyle::Underline,
        ),
        ("cursor-on-match", (4, 10), CursorStyle::Block),
        ("cursor-on-nul", (2, 13), CursorStyle::Block),
        ("cursor-on-header-row", (3, 0), CursorStyle::Block),
        ("cursor-off-grid", (500, 500), CursorStyle::Block),
    ] {
        for drives in [false, true] {
            let suffix = if drives { "-driving" } else { "" };
            camera.shot(&format!("{name}{suffix}"), |renderer, stage| {
                let mut grid = styled_grid(renderer, stage);
                grid.cursor = Some(cursor);
                grid.sticky_header = (cursor.1 == 0).then(|| sticky("make", false, true));
                renderer.set_cursor(how, true);
                let pane = PaneView {
                    origin: pane_origin(stage),
                    main_screen: drives,
                    show_cursor: true,
                    drives_clear_color: drives,
                    headings: crate::looks::HEADINGS,
                    edge: super::panes::NO_ROOM,
                };
                renderer.set_pane_grid(1, &grid, pane);
            });
        }
    }
    pane_again_scenes(camera);
}

/// Two panes of which one decides the padding; a header on a grid
/// too narrow for it; a pane drawn again with other cells.
fn pane_again_scenes(camera: &mut Camera) {
    camera.shot("panes-one-driving", |renderer, stage| {
        let grid = styled_grid(renderer, stage);
        let mut left = styled_grid(renderer, stage);
        left.cursor = Some((3, 15));
        renderer.set_pane_grid(1, &left, driving(pane_origin(stage), false));
        let beside = [stage.px(450.0), stage.px(42.0)];
        renderer.set_pane_grid(2, &grid, view(beside, true, true));
    });
    camera.shot("pane-header-on-narrow-grid", |renderer, stage| {
        let mut grid = TerminalGrid::new(3, 4);
        grid.sticky_header = Some(sticky("a long command", true, false));
        renderer.set_pane_grid(1, &grid, view(pane_origin(stage), false, true));
    });
    camera.shot("pane-drawn-again", |renderer, stage| {
        let grid = styled_grid(renderer, stage);
        let pane = view(pane_origin(stage), false, true);
        renderer.set_pane_grid(1, &grid, pane);
        renderer.set_cursor(CursorStyle::Underline, true);
        let mut again = program_grid(renderer, stage);
        again.sticky_header = Some(sticky("x", false, false));
        renderer.set_pane_grid(1, &again, pane);
    });
}
