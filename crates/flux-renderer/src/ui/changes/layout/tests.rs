//! The column's layout, on a plain screen with cells 10 by 20 pixels.
//! Places are whole pixels, compared whole, as rects, bands and
//! spans.

use super::*;

/// A column in a rect `width` pixels wide and 300 tall, at (100, 50).
fn layout(width: f32) -> Layout {
    Layout::new(Rect::new(100.0, 50.0, width, 300.0), 1.0, (10.0, 20.0))
}

const fn wants(path: usize, note: usize, counts: usize, buttons: bool) -> HeaderWants {
    HeaderWants {
        path,
        note,
        counts,
        buttons,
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
fn a_header_sets_its_parts_from_both_ends() {
    let column = layout(400.0);
    let band = column.band(0).unwrap();
    let place = column.header(band, wants(30, 0, 6, false));
    assert_eq!(place.row, Rect::new(110.0, 90.0, 380.0, 20.0));
    assert_eq!(place.chevron, Rect::new(116.0, 90.0, 20.0, 20.0));
    assert_eq!(
        (place.mark_x, place.path_x),
        (142.0, 162.0),
        "a gap after the chevron and after the mark"
    );
    assert_eq!(place.counts_x, Some(424.0), "against the right end");
    assert_eq!(place.buttons, None, "not asked for");
    assert_eq!(place.note, None);
    assert_eq!(place.path_cells, 25, "up to the gap before the counts");
}

#[test]
fn buttons_sit_left_of_the_counts_and_the_note_left_of_them() {
    let column = layout(400.0);
    let band = column.band(2).unwrap();
    let place = column.header(band, wants(30, 9, 6, true));
    assert_eq!(place.counts_x, Some(424.0));
    let (copy, open) = place.buttons.unwrap();
    assert_eq!(open, Rect::new(398.0, 130.0, 20.0, 20.0));
    assert_eq!(copy, Rect::new(376.0, 130.0, 20.0, 20.0));
    assert_eq!(place.note, Some((280.0, 9)), "against the copy button");
    assert_eq!(place.path_cells, 10, "what the note leaves, less a cell");
}

#[test]
fn a_short_path_is_not_cut_and_leaves_the_note_whole() {
    let column = layout(400.0);
    let place = column.header(column.band(0).unwrap(), wants(5, 9, 0, false));
    assert_eq!(place.path_cells, 5);
    assert_eq!(place.note, Some((484.0 - 90.0, 9)));
}

#[test]
fn a_narrow_header_gives_up_the_note_the_counts_then_the_buttons() {
    // 30 cells of column: everything fits but the note is cut.
    let narrow = layout(300.0);
    let place = narrow.header(narrow.band(0).unwrap(), wants(30, 12, 6, true));
    assert!(place.buttons.is_some());
    assert_eq!(place.counts_x, Some(324.0));
    // Room from 162 to 270 is 10 cells: the path keeps 8, a cell
    // between, and 1 left is under the least of a note.
    assert_eq!(place.note, None);
    assert_eq!(place.path_cells, 10);

    // Room for the buttons but not the counts beside them.
    let tighter = layout(240.0);
    let place = tighter.header(tighter.band(0).unwrap(), wants(30, 0, 6, true));
    assert!(place.buttons.is_some());
    assert_eq!(place.counts_x, None);
    let place = tighter.header(tighter.band(0).unwrap(), wants(30, 0, 6, false));
    assert_eq!(
        place.counts_x,
        Some(264.0),
        "the counts, with no buttons asked"
    );

    // Room for neither: the path has the row.
    let tightest = layout(200.0);
    let place = tightest.header(tightest.band(0).unwrap(), wants(30, 4, 6, true));
    assert_eq!(
        (place.buttons, place.counts_x, place.note),
        (None, None, None)
    );
    assert_eq!(place.path_cells, 12);
}

#[test]
fn a_header_too_narrow_for_its_path_has_none() {
    let column = layout(40.0);
    let place = column.header(column.band(0).unwrap(), wants(30, 4, 6, true));
    assert_eq!(place.path_cells, 0);
    assert_eq!(
        (place.buttons, place.counts_x, place.note),
        (None, None, None)
    );
}

#[test]
fn a_lines_numbers_are_set_to_the_right_of_their_columns() {
    let gutter = layout(400.0).gutter(3);
    assert_eq!(
        (gutter.old_x(7), gutter.old_x(123), gutter.old_x(4567)),
        (136.0, 116.0, 116.0),
        "old numbers end at 146; one too wide starts at the column's start"
    );
    assert_eq!(
        (gutter.new_x(7), gutter.new_x(45)),
        (176.0, 166.0),
        "new numbers end at 186, a cell after the old"
    );
    assert_eq!((gutter.sign_x(), gutter.text_x()), (196.0, 216.0));
    let wide = layout(400.0).gutter(5);
    assert_eq!((wide.sign_x(), wide.text_x()), (236.0, 256.0));
}

#[test]
fn a_number_has_as_many_digits_as_it_is_written_with() {
    for (n, want) in [(0, 1), (9, 1), (10, 2), (99, 2), (100, 3), (12_345, 5)] {
        assert_eq!(digits(n), want, "{n}");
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
}

#[test]
fn cells_are_counted_whole() {
    let column = layout(400.0);
    assert_eq!(column.cells_in(99.9), 9);
    assert_eq!(column.cells_in(100.0), 10);
    assert_eq!(column.cells_in(-5.0), 0);
    assert_eq!((column.cells_wide(3), column.cells_wide(0)), (30.0, 0.0));
}
