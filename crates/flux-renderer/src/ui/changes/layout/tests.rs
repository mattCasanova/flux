//! The column's layout, on a plain screen with cells 10 by 20 pixels.
//! Places are whole pixels, compared whole, as rects, bands and
//! spans.

use super::*;

/// A column in a rect `width` pixels wide and 300 tall, at (100, 50).
fn layout(width: f32) -> Layout {
    Layout::new(Rect::new(100.0, 50.0, width, 300.0), 1.0, (10.0, 20.0))
}

const fn wants(path: usize, name: usize, note: usize, counts: usize) -> HeaderWants {
    HeaderWants {
        path,
        name,
        note,
        counts,
    }
}

#[test]
fn rows_start_under_the_strip_and_stop_at_the_rects_foot() {
    // A 40 px strip; 260 px under it hold 13 rows of 20.
    let column = layout(400.0);
    assert_eq!(column.title, Rect::new(100.0, 50.0, 400.0, 40.0));
    assert_eq!(column.fits, 13);
    assert_eq!(column.band(0), Some(Band::new(90.0, 20.0)));
    assert_eq!(column.band(12), Some(Band::new(330.0, 20.0)), "ends at 350");
    assert_eq!(column.band(13), None, "would end past the foot");
    // One pixel short of a row: it does not fit.
    let short = Layout::new(Rect::new(0.0, 0.0, 400.0, 99.0), 1.0, (10.0, 20.0));
    assert_eq!(short.fits, 2);
    let none = Layout::new(Rect::new(0.0, 0.0, 400.0, 30.0), 1.0, (10.0, 20.0));
    assert_eq!(none.fits, 0, "shorter than the strip");
    assert!(!none.title_fits());
    assert_eq!(
        Layout::new(Rect::new(0.0, 0.0, 400.0, 300.0), 1.0, (10.0, 0.0)).fits,
        0
    );
}

#[test]
fn the_strip_and_pads_scale_with_the_screen() {
    let column = Layout::new(Rect::new(0.0, 0.0, 800.0, 600.0), 2.0, (20.0, 40.0));
    assert_eq!(
        column.band(0),
        Some(Band::new(80.0, 40.0)),
        "under an 80 px strip"
    );
    assert_eq!(column.fits, 13);
    assert_eq!(column.card, Span::new(20.0, 780.0));
    assert_eq!(column.inner, Span::new(32.0, 768.0));
}

#[test]
fn a_card_and_its_inside_stay_in_the_rect() {
    for (width, card, inner) in [
        (400.0, Span::new(110.0, 490.0), Span::new(116.0, 484.0)),
        (30.0, Span::new(110.0, 120.0), Span::new(116.0, 116.0)),
        (15.0, Span::new(110.0, 110.0), Span::new(110.0, 110.0)),
        (5.0, Span::new(105.0, 105.0), Span::new(105.0, 105.0)),
    ] {
        let column = layout(width);
        assert_eq!((column.card, column.inner), (card, inner), "{width} wide");
    }
}

#[test]
fn a_header_sets_its_parts_from_both_ends() {
    let column = layout(400.0);
    let band = column.band(0).unwrap();
    let place = column.header(band, wants(20, 8, 0, 6));
    assert_eq!(place.row, Rect::new(110.0, 90.0, 380.0, 20.0));
    assert_eq!(place.chevron, Some(Rect::new(116.0, 90.0, 20.0, 20.0)));
    assert_eq!(
        (place.mark_x, place.path_x),
        (Some(142.0), 162.0),
        "a gap after the chevron and after the mark"
    );
    assert_eq!(place.counts_x, Some(424.0), "against the right end");
    assert_eq!(
        place.buttons,
        Some((
            Rect::new(376.0, 90.0, 20.0, 20.0),
            Rect::new(398.0, 90.0, 20.0, 20.0)
        )),
        "left of the counts, copy then Open"
    );
    assert_eq!((place.note, place.path_cells), (None, 20));
}

#[test]
fn a_note_has_what_the_whole_path_leaves() {
    let column = layout(400.0);
    let place = column.header(column.band(2).unwrap(), wants(10, 8, 30, 6));
    assert_eq!(place.path_cells, 10);
    // From the path's end at 262 to the copy button's gap at 370:
    // ten cells, less one between.
    assert_eq!(place.note, Some((280.0, 9)), "against the copy button");

    // A path of 38 cells and a long note: the note is left off before
    // a letter of the path is given up, and has what the path leaves.
    let short = layout(600.0);
    let place = short.header(short.band(0).unwrap(), wants(38, 11, 50, 6));
    assert_eq!((place.path_cells, place.note), (38, None));
    let wide = layout(700.0);
    let place = wide.header(wide.band(0).unwrap(), wants(38, 11, 50, 6));
    assert_eq!((place.path_cells, place.note), (38, Some((560.0, 11))));
}

/// As a header narrows, its path is cut down to its file's name
/// before any part is given up; then they go in this order: the note,
/// the buttons, the counts, the mark, the chevron; then the name is
/// cut too.
#[test]
fn a_narrow_header_gives_up_its_parts_in_one_order() {
    // Path 30 cells, its name 8, a note of 12, counts of 6. The
    // inside of a header is 32 px less than the column.
    for (width, (chevron, mark, counts, buttons, note), path) in [
        (542.0, (true, true, true, true, true), 30),
        (541.0, (true, true, true, true, false), 30),
        (400.0, (true, true, true, true, false), 20),
        (272.0, (true, true, true, true, false), 8),
        (271.0, (true, true, true, false, false), 12),
        (224.0, (true, true, true, false, false), 8),
        (223.0, (true, true, false, false, false), 14),
        (158.0, (true, true, false, false, false), 8),
        (157.0, (true, false, false, false, false), 9),
        (138.0, (true, false, false, false, false), 8),
        (137.0, (false, false, false, false, false), 10),
        (112.0, (false, false, false, false, false), 8),
        (111.0, (false, false, false, false, false), 7),
        (40.0, (false, false, false, false, false), 0),
        (5.0, (false, false, false, false, false), 0),
    ] {
        let column = layout(width);
        let place = column.header(column.band(0).unwrap(), wants(30, 8, 12, 6));
        let shown = (
            place.chevron.is_some(),
            place.mark_x.is_some(),
            place.counts_x.is_some(),
            place.buttons.is_some(),
            place.note.is_some(),
        );
        assert_eq!(
            (shown, place.path_cells),
            ((chevron, mark, counts, buttons, note), path),
            "{width} wide"
        );
        let end = place.path_x + column.cells_wide(place.path_cells);
        assert!(
            end <= column.inner.to,
            "{width} wide: the path ends at {end}"
        );
    }
}

#[test]
fn a_lines_numbers_are_set_to_the_right_of_their_columns() {
    let gutter = layout(400.0).gutter(3);
    assert_eq!(
        (gutter.old_number(1), gutter.old_number(3)),
        ((136.0, 146.0), (116.0, 146.0)),
        "the old column ends at 146"
    );
    assert_eq!(
        gutter.new_number(2),
        (166.0, 186.0),
        "the new column ends at 186, a cell after the old"
    );
    assert_eq!((gutter.sign(), gutter.text_x()), ((196.0, 206.0), 216.0));
    let wide = layout(400.0).gutter(5);
    assert_eq!((wide.sign(), wide.text_x()), ((236.0, 246.0), 256.0));
}

/// A gutter of any number of digits is counted without overflow, in
/// a debug build too: one too wide for any column puts its numbers,
/// its sign and its text all past the card's end.
#[test]
fn a_gutter_of_any_width_is_counted_without_overflow() {
    let column = layout(400.0);
    for digits in [usize::MAX, usize::MAX / 2] {
        let gutter = column.gutter(digits);
        let ends = [
            gutter.old_number(5).1,
            gutter.new_number(5).0,
            gutter.sign().0,
            gutter.text_x(),
        ];
        assert!(
            ends.iter().all(|x| x.is_finite() && *x > column.inner.to),
            "{digits} digits: {ends:?}"
        );
    }
}

#[test]
fn the_scrollbars_thumb_says_where_the_rows_are() {
    let column = layout(400.0);
    assert_eq!(column.scrollbar(13, 0), None, "all of it fits");
    let (track, thumb) = column.scrollbar(100, 0).unwrap();
    assert_eq!(track, Rect::new(493.0, 90.0, 4.0, 260.0));
    assert_eq!((thumb.y, thumb.height), (90.0, 260.0 * 0.13));
    // At the end, the thumb's foot is the track's, to the pixel.
    let (_, last) = column.scrollbar(100, 87).unwrap();
    let foot = 90.0 + (260.0 - thumb.height).round();
    assert_eq!(last, Rect { y: foot, ..thumb });
    let (_, past) = column.scrollbar(100, 500).unwrap();
    assert_eq!(past, last, "scrolled past the end: at the end");
    // A long column's thumb is never shorter than its least.
    let (_, small) = column.scrollbar(100_000, 0).unwrap();
    assert_eq!(
        small,
        Rect {
            height: 16.0,
            ..thumb
        }
    );
    // The bar is drawn in the pad by the rows only when it fits there.
    assert_eq!(layout(13.0).scrollbar(100, 0), None, "a pad of 3 px");
    let narrow = Layout::new(Rect::new(100.0, 50.0, 14.0, 300.0), 1.0, (10.0, 20.0));
    let (track, _) = narrow.scrollbar(100, 0).unwrap();
    assert_eq!(track, Rect::new(110.0, 90.0, 4.0, 260.0), "a pad of 4 px");
}

#[test]
fn cells_are_counted_whole() {
    let column = layout(400.0);
    assert_eq!(column.cells_in(99.9), 9);
    assert_eq!(column.cells_in(100.0), 10);
    assert_eq!(column.cells_in(-5.0), 0);
    assert_eq!((column.cells_wide(3), column.cells_wide(0)), (30.0, 0.0));
}
