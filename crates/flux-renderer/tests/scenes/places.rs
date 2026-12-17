//! What cannot be seen in a picture: the places the app's pointer
//! handling asks the renderer for, written as text.

use super::card::card_cases;
use super::history::{HISTORY_CASES, history_rows, key_hints};
use super::in_turn::pane_origin;
use super::menu::{MENU_CASES, detail_cases, show_menu, show_no_menu};
use super::overlay::{palette, plus_menu, sheet, sheet_sections};
use super::page::{control_rows, page, page_area};
use super::panes::{CURSOR_CASES, styled_grid, view};
use super::sidebar::{SIDEBAR_CASES, look, tabs};
use crate::stage::{Camera, Stage};
use flux_renderer::{GlyphStyle, HistoryPanel, PageHit, Renderer, RowPart, SidebarList};
use flux_types::{Rect, num};
use std::fmt::Write as _;

/// FNV-1a: the same on every build.
fn hash_of(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// What `at` says at points all over the window (every four points
/// of layout each way), as a hash and a count of the changes along
/// the rows.
pub(super) fn swept(stage: Stage, at: impl Fn(f32, f32) -> String) -> String {
    let (width, height) = stage.window();
    let step = stage.px(4.0);
    let along = |end: f32| {
        (0..)
            .map(move |n: usize| 0.25 + num::f32_from_usize(n) * step)
            .take_while(move |at| *at < end)
    };
    let mut all = String::new();
    let mut changes = 0_usize;
    for y in along(height) {
        let mut last = String::new();
        for x in along(width) {
            let here = at(x, y);
            if here != last {
                changes += 1;
                write!(all, "{x},{y}:{here};").unwrap();
                last = here;
            }
        }
    }
    format!("{:016x} changes={changes}", hash_of(&all))
}

/// Everything the renderer says about where things are, for every
/// kind of screen, as lines of text.
pub(crate) fn places_text(camera: &Camera) -> String {
    let mut out = String::new();
    places_of_measures(&mut out, camera);
    places_of_sidebar(&mut out, camera);
    places_of_menus(&mut out, camera);
    places_of_lists(&mut out, camera);
    places_of_pages(&mut out, camera);
    places_of_overlays(&mut out, camera);
    out
}

/// The sizes the app lays the window out by.
fn places_of_measures(out: &mut String, camera: &Camera) {
    let stage = camera.stage;
    let renderer = camera.renderer(GlyphStyle::Regular);
    writeln!(out, "history_measures {:?}", renderer.history_measures()).unwrap();
    writeln!(out, "rail {:?}", renderer.sidebar_rail_width()).unwrap();
    let fits: Vec<usize> = (0..200)
        .map(|n| renderer.autocomplete_fit(num::f32_from_usize(n) * 7.3 - 20.0))
        .collect();
    writeln!(out, "fit {fits:?}").unwrap();
    for (query, footer) in [(false, false), (false, true), (true, false), (true, true)] {
        let lines = renderer.overlay_body_capacity(query, footer);
        writeln!(out, "body {query} {footer} {lines}").unwrap();
    }
    for height in [0.0, 50.0, 120.0, 333.3, 640.0, 5000.0] {
        let area = Rect::new(0.0, stage.top(), 800.0, height);
        let rows = renderer.page_rows_that_fit(area);
        writeln!(out, "page_fit {height} {rows}").unwrap();
    }
}

/// What of the sidebar every point is over and where its plus and
/// each row is, for every sidebar scene; and that a panel taken down leaves no
/// row behind.
fn places_of_sidebar(out: &mut String, camera: &Camera) {
    let stage = camera.stage;
    for case in SIDEBAR_CASES {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        let (width, labels, floating) = case.look;
        let rows = SidebarList::of_tabs(tabs(case.count));
        let shown = look(stage, width, labels, floating);
        renderer.set_sidebar(&rows, case.focused, case.hovered, shown);
        sidebar_places(out, &renderer, stage, case.name);
        renderer.hide_sidebar();
        sidebar_places(out, &renderer, stage, "gone");
    }
}

/// What of the sidebar on `renderer` every point is over, and where
/// its plus and a few of its rows are.
fn sidebar_places(out: &mut String, renderer: &Renderer, stage: Stage, name: &str) {
    let hits = swept(stage, |x, y| format!("{:?}", renderer.sidebar_hit(x, y)));
    writeln!(out, "sidebar {name} hits {hits}").unwrap();
    let plus = renderer.sidebar_plus_rect();
    writeln!(out, "sidebar {name} plus {plus:?}").unwrap();
    for row in [0, 1, 7, 40] {
        let rect = renderer.sidebar_row_rect(row);
        writeln!(out, "sidebar {name} {row} {rect:?}").unwrap();
    }
}

/// Where the menu on `renderer` is, and which row is at each point.
fn menu_places(out: &mut String, renderer: &Renderer, stage: Stage, tag: &str) {
    let rect = renderer.autocomplete_rect();
    let rows = renderer.autocomplete_rows();
    let card = renderer.autocomplete_detail_rect();
    writeln!(
        out,
        "menu {tag} rect={rect:?} rows={rows:?} detail={card:?}"
    )
    .unwrap();
    let row_at = swept(stage, |x, y| {
        format!("{:?}", renderer.autocomplete_row_at(x, y))
    });
    writeln!(out, "menu {tag} row_at {row_at}").unwrap();
}

/// Every menu of the scenes; and for each with a card, each way the
/// menu goes away, which must forget all of it.
fn places_of_menus(out: &mut String, camera: &Camera) {
    let stage = camera.stage;
    for case in MENU_CASES {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        show_menu(&mut renderer, stage, &case, None);
        menu_places(out, &renderer, stage, case.name);
    }
    for (name, case, about) in detail_cases() {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        let menu = &MENU_CASES[case];
        show_menu(&mut renderer, stage, menu, Some(&about));
        menu_places(out, &renderer, stage, name);
        renderer.set_search_bar("q", None, 0);
        menu_places(out, &renderer, stage, "after-find");
        show_menu(&mut renderer, stage, menu, Some(&about));
        renderer.hide_autocomplete_popup();
        menu_places(out, &renderer, stage, "after-hide");
        show_menu(&mut renderer, stage, menu, Some(&about));
        // Nothing on offer, at a place a menu could well stand.
        show_no_menu(&mut renderer, Some(&about));
        menu_places(out, &renderer, stage, "after-empty");
        show_menu(&mut renderer, stage, menu, Some(&about));
        show_menu(&mut renderer, stage, &MENU_CASES[9], Some(&about));
        menu_places(out, &renderer, stage, "after-too-narrow");
        show_menu(&mut renderer, stage, menu, Some(&about));
        show_menu(&mut renderer, stage, menu, None);
        menu_places(out, &renderer, stage, "after-no-detail");
    }
}

/// The history panel's rows, the card's box, and how far a pane's
/// rows are shifted: shown, then taken down.
fn places_of_lists(out: &mut String, camera: &Camera) {
    let stage = camera.stage;
    let (_, height) = stage.window();
    for case in HISTORY_CASES {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        let panel = HistoryPanel {
            x: stage.px(case.span.0),
            bottom: height - stage.px(60.0),
            width: stage.px(case.span.1),
            title: "History".into(),
            rows: history_rows(case.rows),
            selected: case.selected,
            hints: key_hints(case.hints),
        };
        renderer.set_history_panel(Some(&panel));
        let (rows, rect) = (renderer.history_rows(), renderer.history_panel_rect());
        writeln!(out, "history {} rows={rows:?} rect={rect:?}", case.name).unwrap();
        renderer.set_history_panel(None);
        let (rows, rect) = (renderer.history_rows(), renderer.history_panel_rect());
        writeln!(out, "history gone rows={rows:?} rect={rect:?}").unwrap();
    }
    for (name, card, left, top) in card_cases() {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        renderer.set_sidebar_card(Some(&card), stage.px(left), stage.px(top));
        writeln!(out, "card {name} {:?}", renderer.sidebar_card_rect()).unwrap();
        renderer.set_sidebar_card(None, 0.0, 0.0);
        writeln!(out, "card gone {:?}", renderer.sidebar_card_rect()).unwrap();
    }
    for case in CURSOR_CASES {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        let mut grid = styled_grid(&renderer, stage);
        grid.cursor = case.cursor;
        let pane = view(pane_origin(stage), case.pane.0, case.pane.1);
        renderer.set_pane_grid(7, &grid, pane);
        let shift = renderer.pane_y_shift_rows(7);
        writeln!(out, "shift {} {shift}", case.name).unwrap();
    }
}

/// What of each page every point is over, where each pressable
/// thing's middle is, and that a page drawn twice or taken down
/// leaves nothing behind.
fn places_of_pages(out: &mut String, camera: &Camera) {
    let stage = camera.stage;
    for (name, view, left) in [
        ("top", page(control_rows(), Some(1), 0), 0.0),
        ("scrolled", page(control_rows(), Some(4), 3), 0.0),
        ("past-end", page(control_rows(), Some(0), 30), 0.0),
        ("none", page(Vec::new(), None, 0), 0.0),
        ("beside", page(control_rows(), Some(0), 0), 240.5),
        ("narrow", page(control_rows(), Some(2), 1), 520.0),
    ] {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        let area = page_area(stage, left);
        renderer.set_page(Some(&view), area, None);
        let hits = swept(stage, |x, y| format!("{:?}", renderer.page_hit(x, y)));
        writeln!(out, "page {name} hits {hits}").unwrap();
        page_centers(out, &renderer, name);
        renderer.set_page(Some(&view), area, Some(PageHit::Page));
        let again = swept(stage, |x, y| format!("{:?}", renderer.page_hit(x, y)));
        writeln!(out, "page {name} again {again}").unwrap();
        renderer.set_page(None, area, None);
        let gone = swept(stage, |x, y| format!("{:?}", renderer.page_hit(x, y)));
        writeln!(out, "page {name} gone {gone}").unwrap();
    }
}

/// The middle of every part of every row, and of every section.
fn page_centers(out: &mut String, renderer: &Renderer, name: &str) {
    for row in 0..12 {
        for part in [
            RowPart::Body,
            RowPart::Control,
            RowPart::Less,
            RowPart::More,
        ] {
            let hit = PageHit::Row(row, part);
            let center = renderer.page_center_of(hit);
            writeln!(out, "page {name} {hit:?} {center:?}").unwrap();
        }
    }
    for section in 0..6 {
        let hit = PageHit::Section(section);
        let center = renderer.page_center_of(hit);
        writeln!(out, "page {name} {hit:?} {center:?}").unwrap();
    }
}

/// What of each overlay every point is over, where each row's
/// middle is, what moving the pointer changes, and that a hidden
/// overlay is forgotten.
fn places_of_overlays(out: &mut String, camera: &Camera) {
    let stage = camera.stage;
    let mut headed = palette("s", 0, Some(6));
    headed.sections = sheet_sections();
    headed.columns = 2;
    for (name, panel) in [
        ("sheet1", sheet(1)),
        ("sheet2", sheet(2)),
        ("sheet4", sheet(4)),
        ("sheet0", sheet(0)),
        ("palette", palette("split", 5, Some(2))),
        ("palette-many", palette("a", 60, Some(2))),
        ("palette-none", palette("zzz", 0, None)),
        ("palette-headed", headed),
        ("plus-menu", plus_menu(1, (40, 70))),
        ("plus-menu-at-the-edge", plus_menu(0, (5000, 5000))),
    ] {
        let mut renderer = camera.renderer(GlyphStyle::Regular);
        renderer.set_overlay(Some(&panel));
        let hits = swept(stage, |x, y| format!("{:?}", renderer.overlay_hit(x, y)));
        writeln!(out, "overlay {name} hits {hits}").unwrap();
        for row in 0..16 {
            let center = renderer.overlay_row_center(row);
            writeln!(out, "overlay {name} {row} {center:?}").unwrap();
        }
        let changed: Vec<bool> = [Some(1), Some(1), None, Some(40), Some(2)]
            .into_iter()
            .map(|row| renderer.set_overlay_hover(row))
            .collect();
        let (hover, selected) = (renderer.overlay_hover(), renderer.overlay_selected());
        writeln!(
            out,
            "overlay {name} hover {changed:?} {hover:?} {selected:?}"
        )
        .unwrap();
        renderer.set_overlay(None);
        let hit = renderer.overlay_hit(450.0, 300.0);
        let (hover, selected) = (renderer.overlay_hover(), renderer.overlay_selected());
        writeln!(out, "overlay {name} gone {hit:?} {hover:?} {selected:?}").unwrap();
    }
}
