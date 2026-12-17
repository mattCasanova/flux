//! Tests of the sidebar's layout: where the plus, each row, its close
//! button and the open group's box go, and what a point is over.

use super::*;

/// The full panel, `width` pixels wide, under a titlebar `top`
/// pixels tall, in a window `window_h` pixels tall.
fn layout_in(width: f32, top: f32, scale: f32, window_h: f32) -> Layout {
    let look = SidebarLook {
        width,
        top,
        labels: 1.0,
        floating: false,
        plus_lit: false,
    };
    Layout::new(look, scale, window_h)
}

/// As [`layout_in`], in a 1000 px window.
fn layout(width: f32, top: f32, scale: f32) -> Layout {
    layout_in(width, top, scale, 1000.0)
}

fn hovered(layout: &Layout, index: usize) -> Slot {
    Slot {
        index,
        band: layout.band(index).unwrap(),
        focused: false,
        hovered: true,
        boxed: None,
    }
}

#[test]
fn close_button_sits_inside_the_right_end_of_its_entry() {
    // A 480px panel below a 68px titlebar, on a 2x screen.
    let panel = layout(480.0, 68.0, 2.0);
    let first = panel.close_button(hovered(&panel, 0)).unwrap();
    // Inside the highlight, which ends 12px from the panel's edge.
    assert!(first.x + first.width < 480.0 - 12.0);
    assert!(first.x + first.width > 480.0 - 40.0);
    // In the middle of the entry's height: 68 + 12 + 56 + 46 = 182.
    assert_eq!(first, Rect::new(422.0, 182.0 - 18.0, 36.0, 36.0));
    let third = panel.close_button(hovered(&panel, 2)).unwrap();
    assert_eq!(third, Rect::new(422.0, first.y + 2.0 * 92.0, 36.0, 36.0));
}

#[test]
fn close_button_is_half_the_size_on_a_plain_screen() {
    let panel = layout(240.0, 34.0, 1.0);
    let button = panel.close_button(hovered(&panel, 0)).unwrap();
    assert_eq!((button.width, button.height), (18.0, 18.0));
}

#[test]
fn a_very_narrow_panel_has_no_close_button() {
    let panel = layout(20.0, 0.0, 2.0);
    assert_eq!(panel.close_button(hovered(&panel, 0)), None);
    let button = panel.close_rect(panel.band(0).unwrap());
    assert!(button.x >= 0.0);
    // Just wide enough for the dot's slot and the button.
    let wide = layout(160.0, 0.0, 2.0);
    assert!(wide.close_button(hovered(&wide, 0)).is_some());
}

#[test]
fn only_the_hovered_row_of_a_fully_open_panel_shows_its_button() {
    let panel = layout(480.0, 0.0, 2.0);
    let mut slot = hovered(&panel, 1);
    slot.hovered = false;
    assert_eq!(panel.close_button(slot), None);
    let mut opening = panel;
    opening.look.labels = 0.99;
    assert_eq!(opening.close_button(hovered(&opening, 1)), None);
}

#[test]
fn a_row_that_would_end_past_the_windows_foot_has_no_band() {
    // 12px of pad and a 56px band under the top, 92px rows, a 1000px
    // window: ten fit.
    let panel = layout(480.0, 0.0, 2.0);
    assert_eq!(panel.band(9), Some(Band::new(896.0, 92.0)));
    assert_eq!(panel.band(10), None);
}

/// The places of `rows` rows of `panel`, with `hovered` hovered.
fn drawn(panel: &Layout, rows: usize, hovered: Option<usize>) -> SidebarPlaces {
    let mut places = SidebarPlaces::of(panel.look.width, panel.plus_button());
    for index in 0..rows {
        let Some(band) = panel.band(index) else { break };
        let slot = Slot {
            index,
            band,
            focused: false,
            hovered: hovered == Some(index),
            boxed: None,
        };
        places.add(slot, panel.close_button(slot));
    }
    places
}

#[test]
fn a_point_is_over_the_row_whose_band_holds_it() {
    let panel = layout(480.0, 0.0, 2.0);
    let places = drawn(&panel, 3, None);
    assert_eq!(
        places.hit(5.0, 67.5),
        SidebarHit::Nothing,
        "above the first"
    );
    assert_eq!(places.hit(5.0, 68.0), SidebarHit::Row(0));
    assert_eq!(places.hit(5.0, 159.5), SidebarHit::Row(0));
    assert_eq!(places.hit(5.0, 160.0), SidebarHit::Row(1));
    assert_eq!(places.hit(5.0, 343.5), SidebarHit::Row(2));
    assert_eq!(
        places.hit(5.0, 344.0),
        SidebarHit::Nothing,
        "below the last"
    );
    // Across, any point: the caller says whether it is on the panel.
    assert_eq!(places.hit(900.0, 160.0), SidebarHit::Row(1));
    let rect = places.row_rect(1).unwrap();
    assert_eq!(rect, Rect::new(0.0, 160.0, 480.0, 92.0));
    assert_eq!(places.row_rect(3), None);
}

#[test]
fn the_close_button_is_hit_only_on_the_row_that_shows_it() {
    let panel = layout(480.0, 0.0, 2.0);
    let places = drawn(&panel, 3, Some(1));
    let button = panel.close_button(hovered(&panel, 1)).unwrap();
    let (x, y) = (button.x, button.y);
    assert_eq!(places.hit(x, y), SidebarHit::Close(1));
    assert_eq!(places.hit(x - 0.5, y), SidebarHit::Row(1));
    assert_eq!(places.hit(x + button.width, y), SidebarHit::Row(1));
    assert_eq!(
        places.hit(x, y + 92.0),
        SidebarHit::Row(2),
        "row 2 shows none"
    );
    assert_eq!(drawn(&panel, 3, None).hit(x, y), SidebarHit::Row(1));
}

#[test]
fn rows_past_the_windows_foot_are_not_hit() {
    let panel = layout(480.0, 0.0, 2.0);
    // Row 9 ends at 988; row 10 would end at 1080.
    let places = drawn(&panel, 40, Some(12));
    assert_eq!(places.hit(5.0, 987.5), SidebarHit::Row(9));
    assert_eq!(places.hit(5.0, 988.0), SidebarHit::Nothing);
    assert_eq!(places.close, None, "the hovered row is not drawn");
    assert_eq!(places.row_rect(10), None);
    assert_eq!(SidebarPlaces::none().hit(5.0, 50.0), SidebarHit::Nothing);
}

/// Row `index`'s slot, inside `boxed` if given.
fn plain(layout: &Layout, index: usize, boxed: Option<Rect>) -> Slot {
    Slot {
        hovered: false,
        boxed,
        ..hovered(layout, index)
    }
}

#[test]
fn with_no_box_a_highlight_is_where_it_always_was() {
    // 12 px in at each side, 2 px off the band above and below.
    let panel = layout(480.0, 68.0, 2.0);
    let row = plain(&panel, 1, None);
    assert_eq!(
        panel.highlight(row),
        Rect::new(12.0, 228.0 + 2.0, 456.0, 88.0)
    );
}

#[test]
fn the_box_holds_its_rows_highlights_pulled_in() {
    // Rows 0 to 2 start at 68, 160 and 252; the box is their
    // highlights together, and pulls each in 4 px (2 pt) from its
    // sides, top and foot.
    let panel = layout(480.0, 0.0, 2.0);
    let outer = panel.box_around(0..3).unwrap();
    assert_eq!(outer, Rect::new(12.0, 70.0, 456.0, 3.0 * 92.0 - 4.0));
    let at = |index| panel.highlight(plain(&panel, index, Some(outer)));
    assert_eq!(at(0), Rect::new(16.0, 74.0, 448.0, 84.0), "the group's row");
    assert_eq!(at(1), Rect::new(16.0, 162.0, 448.0, 88.0), "a row between");
    assert_eq!(at(2), Rect::new(16.0, 254.0, 448.0, 84.0), "the last row");
}

#[test]
fn the_box_ends_at_the_last_row_drawn() {
    // Row 9 ends at 988, the last to fit the 1000 px window.
    let panel = layout(480.0, 0.0, 2.0);
    let outer = panel.box_around(5..20).unwrap();
    assert_eq!(num::u32_from_f32(outer.y + outer.height), 986);
    assert_eq!(panel.box_around(10..12), None, "none of its rows drawn");
}

#[test]
fn the_plus_sits_over_the_icons_in_a_band_above_the_rows() {
    // 1x, under a 34 px titlebar: 6 pad, then a 28 px band; the 22 px
    // square is 3 px left of the 16 px icon at 6 + 10 = 16, and 3 px
    // down in the band.
    let plain = layout(240.0, 34.0, 1.0);
    assert_eq!(plain.plus_button(), Some(Rect::new(13.0, 43.0, 22.0, 22.0)));
    assert_eq!(plain.band(0), Some(Band::new(34.0 + 6.0 + 28.0, 46.0)));
    // 2x, under a 68 px titlebar: all of it twice as big.
    let sharp = layout(480.0, 68.0, 2.0);
    assert_eq!(sharp.plus_button(), Some(Rect::new(26.0, 86.0, 44.0, 44.0)));
    assert_eq!(sharp.band(0), Some(Band::new(68.0 + 12.0 + 56.0, 92.0)));
}

#[test]
fn the_plus_is_hit_inside_its_square_and_nowhere_else_in_its_band() {
    // The square is 26..70 across and 18..62 down; the band 12..68.
    let panel = layout(480.0, 0.0, 2.0);
    let places = drawn(&panel, 3, None);
    assert_eq!(places.plus(), Some(Rect::new(26.0, 18.0, 44.0, 44.0)));
    for (x, y) in [(26.0, 18.0), (69.5, 61.5), (48.0, 40.0)] {
        assert_eq!(places.hit(x, y), SidebarHit::Plus, "at {x},{y}");
    }
    for (x, y, what) in [
        (25.5, 40.0, "left of it"),
        (70.0, 40.0, "right of it"),
        (300.0, 40.0, "far right, level with it"),
        (48.0, 17.5, "above it"),
        (48.0, 62.0, "below it, in the band"),
        (48.0, 67.5, "at the band's foot"),
    ] {
        assert_eq!(places.hit(x, y), SidebarHit::Nothing, "{what}");
    }
    assert_eq!(places.hit(48.0, 68.0), SidebarHit::Row(0), "under the band");
}

#[test]
fn the_plus_stays_put_as_a_rail_opens() {
    // The rail at 2x: (12 + 20) * 2 + 32 = 96 px; the plus is inside
    // it, and where it is on the full panel.
    let rail = layout(96.0, 0.0, 2.0);
    let full = layout(480.0, 0.0, 2.0);
    let square = rail.plus_button().unwrap();
    assert!(square.x + square.width <= 96.0);
    assert_eq!(full.plus_button(), Some(square));
}

#[test]
fn with_no_room_for_the_plus_there_is_no_band() {
    // A panel narrower than the square's right edge (70 px at 2x):
    // no plus, and the rows start where the band would have.
    let narrow = layout(69.0, 0.0, 2.0);
    assert_eq!(narrow.plus_button(), None);
    assert_eq!(narrow.band(0), Some(Band::new(12.0, 92.0)));
    let places = drawn(&narrow, 3, None);
    assert_eq!(places.plus(), None);
    assert_eq!(places.hit(48.0, 40.0), SidebarHit::Row(0));
    // Just wide enough: the plus, and the rows under its band.
    assert!(layout(70.0, 0.0, 2.0).plus_button().is_some());
    // A window whose foot is above the band's (12 + 56 = 68): none.
    let short = layout_in(480.0, 0.0, 2.0, 67.0);
    assert_eq!(short.plus_button(), None);
    assert!(layout_in(480.0, 0.0, 2.0, 68.0).plus_button().is_some());
    assert_eq!(SidebarPlaces::none().plus(), None);
}
