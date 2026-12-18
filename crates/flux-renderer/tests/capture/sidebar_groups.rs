//! The sidebar with groups: what a point on a group's row, or beside
//! the open group's box, is over, and where the box is drawn.

use super::pixels::renderer;
use super::sidebar::{full, tab};
use flux_renderer::{GroupRow, Renderer, SidebarHit, SidebarList, SidebarRow, TabStatus};
use flux_types::{Rect, num};

/// The panel's width, in pixels, on a 2x screen.
const WIDTH: f32 = 460.0;

/// An open group of two tabs, then a closed group: rows 0 (the open
/// group), 1 and 2 (its tabs) in the box, and 3 (the closed group).
fn two_groups() -> SidebarList {
    let group = |name: &str| {
        SidebarRow::Group(GroupRow {
            name: name.into(),
            count: 2,
            mark: TabStatus::Running,
            hint: "⇧⌘1".into(),
        })
    };
    SidebarList {
        rows: vec![
            group("flux"),
            SidebarRow::Tab(tab("a", TabStatus::Idle)),
            SidebarRow::Tab(tab("b", TabStatus::Idle)),
            group("sites"),
        ],
        open_box: Some(0..3),
        name_field: None,
    }
}

/// What each pixel across the middle of a row drawn at `rect` is
/// over.
fn across(renderer: &Renderer, rect: Rect) -> Vec<SidebarHit> {
    let y = rect.y + rect.height * 0.5;
    (0..num::u32_from_f32(WIDTH))
        .map(|x| renderer.sidebar_hit(num::f32_from_u32(x), y))
        .collect()
}

/// A group's row has no close button: hovered in the full panel, open
/// or closed, in front or not, every point of it is the row. A tab's
/// row, hovered, has one.
#[test]
fn a_group_row_has_no_close_part() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_ui_scale(2.0);
    for (focused, hovered) in [(1, 0), (1, 3), (0, 0), (3, 3)] {
        super::sidebar::show(
            &mut renderer,
            &two_groups(),
            focused,
            Some(hovered),
            full(WIDTH),
        );
        let row = renderer.sidebar_row_rect(hovered).expect("drawn");
        let hits = across(&renderer, row);
        let stray = hits.iter().filter(|hit| **hit != SidebarHit::Row(hovered));
        let stray: Vec<_> = stray.collect();
        assert!(
            stray.is_empty(),
            "row {hovered}, row {focused} in front: {stray:?}"
        );
    }
    super::sidebar::show(&mut renderer, &two_groups(), 1, Some(2), full(WIDTH));
    let row = renderer.sidebar_row_rect(2).expect("drawn");
    assert!(across(&renderer, row).contains(&SidebarHit::Close(2)));
}

/// The box adds no height: the rows lie one under the other as tabs'
/// rows do, and the row under a group's row is the next in the list,
/// from its first pixel.
#[test]
fn the_row_below_a_group_row_is_the_next() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_ui_scale(2.0);
    super::sidebar::show(&mut renderer, &two_groups(), 1, None, full(WIDTH));
    let rect = |row: usize| renderer.sidebar_row_rect(row).expect("drawn");
    let whole = num::u32_from_f32;
    for row in 0..4 {
        let (top, height) = (rect(row).y, rect(row).height);
        assert_eq!(whole(height), 92, "row {row}'s height");
        assert_eq!(renderer.sidebar_hit(100.0, top), SidebarHit::Row(row));
        let last = top + height - 0.5;
        assert_eq!(renderer.sidebar_hit(100.0, last), SidebarHit::Row(row));
    }
    for row in 0..3 {
        assert_eq!(whole(rect(row + 1).y), whole(rect(row).y) + 92, "row {row}");
    }
    let foot = rect(3).y + rect(3).height;
    assert_eq!(renderer.sidebar_hit(100.0, foot), SidebarHit::Nothing);
}

/// The open group's box keeps out of the resize strip: the app takes
/// 3 of the screen's points either side of the panel's edge for it,
/// and in those inside the panel the box changes no pixel. Its
/// outline is where a highlight's side is, 6 of the UI's points in.
/// On a 2x screen; on it with the UI a quarter larger (2.5 pixels a
/// point); and on a plain screen with the UI at its smallest, a 9
/// point font where the UI is drawn for 13 (the box nearest the
/// strip).
#[test]
fn the_box_keeps_out_of_the_resize_strip() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    // (the UI's pixels a point, the strip inside the edge in pixels,
    // the box's side in from the edge in pixels)
    for (scale, strip, inset) in [(2.0, 6, 12), (2.5, 6, 15), (9.0 / 13.0, 3, 4)] {
        renderer.set_ui_scale(scale);
        super::sidebar::show(&mut renderer, &two_groups(), 9, None, full(WIDTH));
        let boxed = renderer.capture().unwrap();
        let plain = SidebarList {
            open_box: None,
            ..two_groups()
        };
        super::sidebar::show(&mut renderer, &plain, 9, None, full(WIDTH));
        let unboxed = renderer.capture().unwrap();
        let rows = |row: usize| renderer.sidebar_row_rect(row).expect("drawn");
        let (top, foot) = (rows(0).y, rows(2).y + rows(2).height);
        let (top, foot) = (num::u32_from_f32(top), num::u32_from_f32(foot));
        let changed = |x: u32| (top..foot).any(|y| boxed.pixel(x, y) != unboxed.pixel(x, y));
        let edge = num::u32_from_f32(WIDTH);
        let reaches = (edge - strip..edge).any(changed);
        assert!(!reaches, "at {scale}: the box reaches the strip");
        // From the box's right side to the strip, nothing either.
        assert!(!(edge - inset..edge).any(changed), "at {scale}");
        assert!(
            changed(edge - inset - 1),
            "at {scale}: the box's right side"
        );
        assert!(changed(inset), "at {scale}: its left side");
    }
}
