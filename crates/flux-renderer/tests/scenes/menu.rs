//! Scenes of the completion menu, the card beside it, and the find bar.

use crate::stage::{Camera, Stage};
use flux_renderer::{
    CompletionMenu, INPUT_PREFIX_COLS, InputBar, MenuDetail, MenuSide, PopupKind, Renderer,
};

pub(super) fn candidates(count: usize) -> Vec<(String, PopupKind)> {
    [
        ("audits/", PopupKind::Directory),
        ("plan-2026-10-22.md", PopupKind::File),
        ("current", PopupKind::Symlink),
        ("fifo", PopupKind::Other),
        (
            "a-directory-with-a-very-long-name-indeed-longer-than-any-menu-will-show/",
            PopupKind::Directory,
        ),
        ("日本語.txt", PopupKind::File),
    ]
    .into_iter()
    .cycle()
    .take(count)
    .map(|(name, kind)| (name.to_string(), kind))
    .collect()
}

pub(super) fn detail(path: &str, facts: &[&str], mode: Option<&str>) -> MenuDetail {
    MenuDetail {
        path: path.into(),
        facts: facts.iter().map(|fact| (*fact).to_string()).collect(),
        mode: mode.map(str::to_string),
    }
}

pub(super) struct MenuCase {
    pub(super) name: &'static str,
    count: usize,
    selected: usize,
    /// The pane's left edge and width in points, the cursor's column,
    /// and the top of the cursor's row in points.
    place: (f32, f32, usize, f32),
}

pub(super) const MENU_CASES: [MenuCase; 11] = [
    MenuCase {
        name: "menu-one",
        count: 1,
        selected: 0,
        place: (0.0, 640.0, 5, 400.0),
    },
    MenuCase {
        name: "menu-kinds",
        count: 4,
        selected: 1,
        place: (0.0, 640.0, 5, 400.0),
    },
    MenuCase {
        name: "menu-long-name",
        count: 6,
        selected: 4,
        place: (0.0, 640.0, 5, 400.0),
    },
    MenuCase {
        name: "menu-lit-off-list",
        count: 3,
        selected: 9,
        place: (0.0, 640.0, 5, 400.0),
    },
    MenuCase {
        name: "menu-at-the-right-edge",
        count: 4,
        selected: 3,
        place: (0.0, 640.0, 70, 400.0),
    },
    MenuCase {
        name: "menu-at-the-top",
        count: 6,
        selected: 0,
        place: (0.0, 640.0, 10, 40.0),
    },
    MenuCase {
        name: "menu-in-a-right-pane",
        count: 4,
        selected: 2,
        place: (320.5, 310.0, 12, 400.0),
    },
    MenuCase {
        name: "menu-narrow-pane",
        count: 6,
        selected: 4,
        place: (100.0, 200.0, 4, 400.0),
    },
    MenuCase {
        name: "menu-no-room-for-kinds",
        count: 2,
        selected: 0,
        place: (100.0, 120.0, 4, 400.0),
    },
    MenuCase {
        name: "menu-too-narrow",
        count: 2,
        selected: 0,
        place: (100.0, 40.0, 4, 400.0),
    },
    MenuCase {
        name: "menu-many",
        count: 14,
        selected: 13,
        place: (0.0, 640.0, 20, 420.0),
    },
];

pub(super) fn show_menu(
    renderer: &mut Renderer,
    stage: Stage,
    case: &MenuCase,
    detail: Option<&MenuDetail>,
) {
    let (x, width, col, row_y) = case.place;
    renderer.set_autocomplete_popup(&CompletionMenu {
        candidates: &candidates(case.count),
        selected: case.selected,
        pane_x: stage.px(x),
        pane_w: stage.px(width),
        col,
        row_y: stage.px(row_y),
        side: MenuSide::Above,
        count: None,
        detail,
    });
}

/// The menu where it is not above the cursor with every entry in
/// view: below the line being typed, and part-way down a long list.
fn menus_below_and_scrolled(camera: &mut Camera) {
    // In a pane too short for a row above the cursor: below it, the
    // first row nearest the line being typed, the card beside the
    // row stood on.
    camera.shot("menu-below", |renderer, stage| {
        let about = detail("audits/", &["Directory · 3 items"], Some("rwxr-xr-x"));
        renderer.set_autocomplete_popup(&CompletionMenu {
            candidates: &candidates(4),
            selected: 0,
            pane_x: 0.0,
            pane_w: stage.px(640.0),
            col: 5,
            row_y: stage.top() + stage.px(8.0),
            side: MenuSide::Below,
            count: None,
            detail: Some(&about),
        });
    });
    // Below the line being typed, two rows, and a card taller than
    // they are: it starts with the menu and leaves the line clear.
    camera.shot("menu-below-bar", |renderer, stage| {
        let typed = "ls au";
        let bar_y = stage.top() + stage.px(40.0);
        renderer.set_input_bars(&[InputBar {
            origin: [0.0, bar_y],
            width: stage.px(640.0),
            text: typed.into(),
            cursor: Some((0, typed.chars().count())),
            paint: Vec::new(),
        }]);
        let about = detail(
            "plans/audits/",
            &["Directory · 3 items", "Changed 2 days ago"],
            Some("rwxr-xr-x"),
        );
        renderer.set_autocomplete_popup(&CompletionMenu {
            candidates: &candidates(2),
            selected: 0,
            pane_x: 0.0,
            pane_w: stage.px(640.0),
            col: typed.chars().count() + INPUT_PREFIX_COLS,
            row_y: bar_y + renderer.cell_metrics().height,
            side: MenuSide::Below,
            count: None,
            detail: Some(&about),
        });
    });
    // The middle of a list longer than the menu: under the rows, how
    // far down it is.
    camera.shot("menu-scrolled", |renderer, stage| {
        let all = candidates(30);
        let about = detail("fifo", &["Special"], None);
        renderer.set_autocomplete_popup(&CompletionMenu {
            candidates: all.get(12..18).unwrap_or(&[]),
            selected: 3,
            pane_x: 0.0,
            pane_w: stage.px(640.0),
            col: 5,
            row_y: stage.px(400.0),
            side: MenuSide::Above,
            count: Some((16, 30)),
            detail: Some(&about),
        });
    });
}

pub(crate) fn menu_scenes(camera: &mut Camera) {
    for case in MENU_CASES {
        camera.shot(case.name, |renderer, stage| {
            show_menu(renderer, stage, &case, None);
        });
    }
    menus_below_and_scrolled(camera);
    camera.shot("menu-none", |renderer, stage| {
        show_menu(renderer, stage, &MENU_CASES[1], None);
        // Nothing on offer: no menu, though the place asked for
        // is one a menu could well stand in.
        renderer.set_autocomplete_popup(&CompletionMenu {
            candidates: &[],
            selected: 0,
            pane_x: 0.0,
            pane_w: 400.0,
            col: 3,
            row_y: 300.0,
            side: MenuSide::Above,
            count: None,
            detail: None,
        });
    });
}

/// Each card beside the menu, with the menu it stands beside.
pub(super) fn detail_cases() -> Vec<(&'static str, usize, MenuDetail)> {
    let long = "crates/flux-terminal/src/state/a-folder-with-a-long-name/and-another/search.rs";
    let facts = ["Directory · 12 items", "Changed 2 days ago"];
    vec![
        (
            "detail-full",
            1,
            detail("plans/laravel-rust/", &facts, Some("rwxr-xr-x")),
        ),
        (
            "detail-path-only",
            1,
            detail("plans/laravel-rust/", &[], None),
        ),
        ("detail-facts-only", 1, detail("", &facts, None)),
        ("detail-mode-only", 1, detail("", &[], Some("rw-r--r--"))),
        (
            "detail-long-path",
            1,
            detail(long, &facts, Some("rw-r--r--")),
        ),
        ("detail-empty", 1, detail("", &[], None)),
        (
            "detail-on-the-left",
            4,
            detail("plans/", &facts, Some("rwx------")),
        ),
        (
            "detail-by-the-top",
            5,
            detail(long, &facts, Some("rwx------")),
        ),
        (
            "detail-cut-to-its-room",
            6,
            detail(long, &facts, Some("rwxr-xr-x")),
        ),
        ("detail-no-room", 7, detail("plans/", &facts, None)),
        (
            "detail-last-row",
            10,
            detail(
                "plans/",
                &["A long fact that is cut where the card ends, as any line is"],
                None,
            ),
        ),
    ]
}

pub(crate) fn menu_detail_scenes(camera: &mut Camera) {
    for (name, case, detail) in detail_cases() {
        camera.shot(name, |renderer, stage| {
            show_menu(renderer, stage, &MENU_CASES[case], Some(&detail));
        });
    }
}

pub(crate) fn find_bar_scenes(camera: &mut Camera) {
    let long = "a query so long that the bar it is typed into is wider than the window ".repeat(3);
    for (name, query, position, total) in [
        ("find-empty", "", None, 0),
        ("find-no-matches", "zzz", None, 0),
        ("find-at-a-match", "cargo", Some(3), 12),
        ("find-no-position", "cargo", None, 12),
        ("find-long", long.as_str(), Some(1), 1),
    ] {
        camera.shot(name, |renderer, _| {
            renderer.set_search_bar(query, position, total);
        });
    }
}
