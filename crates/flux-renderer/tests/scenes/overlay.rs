//! Scenes of the overlay: cheat sheets, palettes, both in small
//! windows, and the menu let down from the sidebar's plus.

use crate::stage::{Camera, Stage};
use flux_renderer::{OverlayPanel, OverlayRow, OverlaySection};
use flux_types::num;

pub(super) fn section(heading: Option<&str>, rows: &[(&str, &str)]) -> OverlaySection {
    OverlaySection {
        heading: heading.map(str::to_string),
        rows: rows
            .iter()
            .map(|(label, hint)| OverlayRow {
                label: (*label).into(),
                hint: (*hint).into(),
            })
            .collect(),
    }
}

/// The shortcut sheet's content: headed groups of different lengths.
pub(super) fn sheet_sections() -> Vec<OverlaySection> {
    vec![
        section(
            Some("Tabs"),
            &[
                ("New tab", "Cmd+T"),
                ("Close tab", "Cmd+W"),
                ("Next tab", "Ctrl+Tab"),
                ("Previous tab", "Ctrl+Shift+Tab"),
            ],
        ),
        section(
            Some("Panes"),
            &[
                ("Split right", "Cmd+D"),
                ("Split down", "Cmd+Shift+D"),
                ("A label with no shortcut", ""),
                ("", "Hint only"),
            ],
        ),
        section(None, &[("Find", "Cmd+F"), ("Settings", "Cmd+,")]),
        section(
            Some("A heading much longer than any of the rows under it, to be cut"),
            &[(
                "Zoom the pane in focus until it fills the window",
                "Cmd+Shift+Enter",
            )],
        ),
        section(
            Some("Text"),
            &[
                ("Bigger", "Cmd+="),
                ("Smaller", "Cmd+-"),
                ("Reset", "Cmd+0"),
            ],
        ),
    ]
}

pub(super) fn sheet(columns: usize) -> OverlayPanel {
    OverlayPanel {
        title: "Keyboard shortcuts".into(),
        sections: sheet_sections(),
        columns,
        footer: "Esc to close · every shortcut can be changed in the settings file".into(),
        ..OverlayPanel::default()
    }
}

pub(super) fn palette(query: &str, rows: usize, selected: Option<usize>) -> OverlayPanel {
    let all = [
        ("Split right", "Cmd+D"),
        ("Change theme", ""),
        ("Open settings", "Cmd+,"),
        (
            "Toggle the sidebar and keep it that way from now on, in every window",
            "Cmd+B",
        ),
        ("Close tab", "Cmd+W"),
    ];
    let rows: Vec<_> = all.iter().copied().cycle().take(rows).collect();
    OverlayPanel {
        title: "Commands".into(),
        query: Some(query.into()),
        sections: vec![section(None, &rows)],
        selected,
        columns: 1,
        footer: "↑↓ to move · Enter to run".into(),
        min_column_cells: 56,
        clear_backdrop: false,
        menu_at: None,
    }
}

pub(crate) fn sheet_scenes(camera: &mut Camera) {
    let mut bare = sheet(1);
    bare.title = String::new();
    bare.footer = String::new();
    bare.sections.truncate(1);
    let mut clear = sheet(2);
    clear.clear_backdrop = true;
    let empty = OverlayPanel {
        title: "Nothing here".into(),
        columns: 1,
        ..OverlayPanel::default()
    };
    for (name, panel) in [
        ("sheet-one-column", sheet(1)),
        ("sheet-two-columns", sheet(2)),
        ("sheet-three-columns", sheet(3)),
        ("sheet-four-columns", sheet(4)),
        ("sheet-no-columns-asked", sheet(0)),
        ("sheet-bare", bare),
        ("sheet-clear-backdrop", clear),
        ("sheet-empty", empty),
    ] {
        camera.shot(name, |renderer, _| renderer.set_overlay(Some(&panel)));
    }
}

pub(crate) fn palette_scenes(camera: &mut Camera) {
    let long = "W".repeat(90);
    let mut no_footer = palette("the", 3, Some(1));
    no_footer.footer = String::new();
    no_footer.min_column_cells = 0;
    for (name, panel, hover) in [
        ("palette-empty-query", palette("", 5, Some(0)), None),
        ("palette-typed", palette("split", 5, Some(2)), None),
        ("palette-hovered", palette("split", 5, Some(2)), Some(4)),
        (
            "palette-hover-on-selected",
            palette("s", 5, Some(3)),
            Some(3),
        ),
        ("palette-hover-off-list", palette("s", 2, Some(0)), Some(40)),
        ("palette-nothing-selected", palette("x", 4, None), Some(1)),
        ("palette-no-results", palette("zzz", 0, None), None),
        ("palette-long-query", palette(&long, 3, Some(0)), None),
        ("palette-more-than-fit", palette("a", 60, Some(2)), None),
        ("palette-no-footer", no_footer, None),
    ] {
        camera.shot(name, |renderer, _| {
            renderer.set_overlay(Some(&panel));
            renderer.set_overlay_hover(hover);
        });
    }
}

/// Panels in windows too small for them: more columns, then cut.
pub(crate) fn overlay_window_scenes(camera: &mut Camera) {
    for (name, panel, window) in [
        ("sheet-short-window", sheet(1), (900.0, 300.0)),
        ("sheet-very-short-window", sheet(2), (900.0, 150.0)),
        ("sheet-narrow-window", sheet(2), (300.0, 600.0)),
        ("sheet-tiny-window", sheet(3), (120.0, 90.0)),
        (
            "palette-narrow-window",
            palette("split", 5, Some(4)),
            (260.0, 400.0),
        ),
        (
            "palette-short-window",
            palette("split", 9, Some(8)),
            (700.0, 170.0),
        ),
    ] {
        camera.shot(name, |renderer, stage| {
            renderer.resize(
                num::u32_from_f32(stage.px(window.0)),
                num::u32_from_f32(stage.px(window.1)),
            );
            renderer.set_overlay(Some(&panel));
            renderer.set_overlay_hover(Some(1));
        });
    }
}

/// The plus's menu, its row `selected` picked, let down from `at`.
pub(super) fn plus_menu(selected: usize, at: (u32, u32)) -> OverlayPanel {
    OverlayPanel {
        sections: vec![section(
            None,
            &[("New tab", "Cmd+T"), ("New group", "Cmd+Shift+T")],
        )],
        selected: Some(selected),
        columns: 1,
        clear_backdrop: true,
        menu_at: Some(at),
        ..OverlayPanel::default()
    }
}

/// A point near the window's top left corner, below the titlebar:
/// about where the plus of a sidebar would be.
fn under_the_plus(stage: Stage) -> (u32, u32) {
    (
        num::u32_from_f32(stage.px(13.0)),
        num::u32_from_f32(stage.top() + stage.px(31.0)),
    )
}

/// The plus's menu: its first row picked, its second, and let down
/// from the window's bottom right corner (moved up and left into the
/// window), the pointer on its other row.
pub(crate) fn plus_menu_scenes(camera: &mut Camera) {
    for (name, selected, corner, hover) in [
        ("plus-menu", 0, false, None),
        ("plus-menu-second-row", 1, false, Some(0)),
        ("plus-menu-at-the-edge", 0, true, Some(1)),
    ] {
        camera.shot(name, |renderer, stage| {
            let at = if corner {
                (stage.width, stage.height)
            } else {
                under_the_plus(stage)
            };
            renderer.set_overlay(Some(&plus_menu(selected, at)));
            renderer.set_overlay_hover(hover);
        });
    }
}
