// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_math::num::{
    ceil_usize, f32_from_f64, f32_from_i32, f32_from_u8, f32_from_u32, floor_isize, floor_u16,
    floor_usize, nearest_u8, usize_from_u32, whole_i64, whole_pixels,
};
use flux_math::{GridSize, Padding, Point, Rect, RowPart, RowsDown, RowsTall, RowsUp, Scale};

const RETINA: Scale = Scale(2.0);
const RECT: Rect = Rect::new(10.0, 20.0, 30.0, 40.0);

#[test]
fn a_point_is_one_pixel_at_scale_one() {
    assert_eq!(Scale(1.0).pixels(230.0), 230.0);
}

#[test]
fn a_retina_screen_has_two_pixels_to_a_point() {
    assert_eq!(RETINA.pixels(230.0), 460.0);
    assert_eq!(RETINA.pixels(1.5), 3.0);
}

#[test]
fn an_odd_pixel_on_retina_is_half_a_point() {
    assert_eq!(RETINA.points(301.0), 150.5);
}

#[test]
fn pixels_and_back_is_where_it_started() {
    let between = Scale(1.25);
    assert_eq!(between.points(between.pixels(96.0)), 96.0);
}

#[test]
fn its_far_edges_are_its_origin_plus_its_size() {
    assert_eq!((RECT.right(), RECT.bottom()), (40.0, 60.0));
}

#[test]
fn the_top_left_corner_is_inside() {
    assert!(RECT.contains(Point::new(10.0, 20.0)));
}

#[test]
fn the_right_and_bottom_edges_are_outside() {
    assert!(!RECT.contains(Point::new(40.0, 30.0)));
    assert!(!RECT.contains(Point::new(20.0, 60.0)));
}

#[test]
fn a_point_beside_the_rect_is_outside() {
    assert!(!RECT.contains(Point::new(9.9, 30.0)));
}

#[test]
fn a_point_on_the_line_between_two_rects_is_in_one() {
    let left = Rect::new(0.0, 0.0, 10.0, 10.0);
    let right = Rect::new(10.0, 0.0, 10.0, 10.0);
    let on_the_line = Point::new(10.0, 5.0);
    assert!(!left.contains(on_the_line));
    assert!(right.contains(on_the_line));
}

#[test]
fn a_rect_with_no_size_holds_nothing() {
    let empty = Rect::new(5.0, 5.0, 0.0, 0.0);
    assert!(!empty.contains(Point::new(5.0, 5.0)));
}

#[test]
fn two_rects_share_what_both_hold() {
    let other = Rect::new(30.0, 10.0, 30.0, 30.0);
    let shared = Rect::new(30.0, 20.0, 10.0, 20.0);
    assert_eq!(RECT.intersection(other), shared);
    assert_eq!(other.intersection(RECT), shared);
}

#[test]
fn a_rect_inside_another_is_what_they_share() {
    let inside = Rect::new(15.0, 25.0, 5.0, 5.0);
    assert_eq!(RECT.intersection(inside), inside);
    assert_eq!(RECT.intersection(RECT), RECT);
}

#[test]
fn rects_that_only_touch_or_lie_apart_share_nothing() {
    let touching = Rect::new(40.0, 20.0, 10.0, 40.0);
    let apart = Rect::new(100.0, 100.0, 10.0, 10.0);
    let inside_out = Rect::new(30.0, 30.0, -10.0, 10.0);
    for other in [touching, apart, inside_out] {
        let shared = RECT.intersection(other);
        assert!(
            shared.size.width == 0.0 || shared.size.height == 0.0,
            "{other:?} shares {shared:?}"
        );
        assert!(shared.size.width >= 0.0 && shared.size.height >= 0.0);
        assert!(!shared.contains(shared.origin), "{shared:?}");
    }
}

#[test]
fn a_rect_inside_its_padding_starts_that_far_in_and_ends_that_far_short() {
    let inside = RECT.inset(Padding::new(4.0, 7.0));
    assert_eq!(inside, Rect::new(14.0, 27.0, 22.0, 26.0));
    assert_eq!((inside.right(), inside.bottom()), (36.0, 53.0));
}

#[test]
fn no_padding_leaves_a_rect_as_it_is() {
    assert_eq!(RECT.inset(Padding::NONE), RECT);
    assert_eq!(Padding::NONE, Padding::default());
}

#[test]
fn a_rect_smaller_than_its_padding_has_nothing_inside_it_each_way_on_its_own() {
    assert_eq!(
        RECT.inset(Padding::new(16.0, 7.0)),
        Rect::new(26.0, 27.0, 0.0, 26.0)
    );
    assert_eq!(
        RECT.inset(Padding::new(4.0, 30.0)),
        Rect::new(14.0, 50.0, 22.0, 0.0)
    );
}

#[test]
fn a_value_with_no_fraction_is_its_whole_number() {
    assert_eq!(whole_i64(269.0), Some(269));
    assert_eq!(whole_i64(-3.0), Some(-3));
    assert_eq!(whole_i64(0.0), Some(0));
    assert_eq!(whole_i64(16_777_216.0), Some(16_777_216));
}

#[test]
fn a_fraction_a_value_too_big_and_not_a_number_are_no_whole_number() {
    assert_eq!(whole_i64(269.5), None);
    assert_eq!(whole_i64(1.0e30), None);
    assert_eq!(whole_i64(f32::INFINITY), None);
    assert_eq!(whole_i64(f32::NAN), None);
}

#[test]
fn every_u32_fits_a_usize() {
    assert_eq!(usize_from_u32(u32::MAX), 4_294_967_295);
}

#[test]
fn an_f64_keeps_a_value_an_f32_holds_and_rounds_one_it_does_not() {
    assert_eq!(f32_from_f64(0.25), 0.25);
    assert_eq!(f32_from_f64(-1.5), -1.5);
    assert_eq!(f32_from_f64(0.1), 0.1_f32);
}

#[test]
fn whole_numbers_up_to_2_to_the_24_stay_exact() {
    assert_eq!(f32_from_i32(-2048), -2048.0);
    assert_eq!(f32_from_u32(16_777_216), 16_777_216.0);
}

#[test]
fn every_byte_is_an_exact_f32() {
    assert_eq!(f32_from_u8(0), 0.0);
    assert_eq!(f32_from_u8(255), 255.0);
}

#[test]
fn a_byte_is_the_nearest_and_held_to_0_to_255() {
    assert_eq!(nearest_u8(127.5), 128);
    assert_eq!(nearest_u8(300.0), 255);
    assert_eq!(nearest_u8(-4.0), 0);
    assert_eq!(nearest_u8(f32::NAN), 0);
}

#[test]
fn a_count_is_rounded_down_and_held_to_what_a_u16_holds() {
    assert_eq!(floor_u16(79.999), 79);
    assert_eq!(floor_u16(80.0), 80);
    assert_eq!(floor_u16(0.9), 0);
    assert_eq!(floor_u16(-2.5), 0);
    assert_eq!(floor_u16(f32::NAN), 0);
    assert_eq!(floor_u16(f32::INFINITY), u16::MAX);
    assert_eq!(floor_u16(70_000.0), u16::MAX);
}

#[test]
fn a_side_rounds_to_the_nearest_whole_pixel() {
    assert_eq!(whole_pixels(16.4), 16);
    assert_eq!(whole_pixels(16.5), 17);
    assert_eq!(whole_pixels(31.999), 32);
}

#[test]
fn a_side_below_zero_or_not_a_number_is_no_pixels() {
    assert_eq!(whole_pixels(-3.0), 0);
    assert_eq!(whole_pixels(f32::NAN), 0);
}

#[test]
fn a_side_too_big_for_a_u32_is_the_biggest_one() {
    assert_eq!(whole_pixels(f32::INFINITY), u32::MAX);
}

#[test]
fn a_number_of_rows_is_rounded_down_below_zero_too() {
    assert_eq!(floor_isize(2.9), 2);
    assert_eq!(floor_isize(-0.25), -1);
    assert_eq!(floor_isize(-3.0), -3);
    assert_eq!(floor_isize(f32::NAN), 0);
    assert_eq!(floor_isize(f32::INFINITY), isize::MAX);
}

#[test]
fn a_count_that_is_no_whole_number_is_rounded_as_asked_and_is_never_under_none() {
    assert_eq!((floor_usize(2.9), ceil_usize(2.1)), (2, 3));
    assert_eq!((floor_usize(-2.9), ceil_usize(-2.1)), (0, 0));
    assert_eq!((floor_usize(f64::NAN), ceil_usize(f64::NAN)), (0, 0));
}

#[test]
fn a_part_of_a_row_is_from_none_to_just_under_a_whole_row() {
    assert_eq!(RowPart::new(0.25).get().to_bits(), 0.25_f32.to_bits());
    assert_eq!(RowPart::new(-0.5), RowPart::NONE);
    assert_eq!(RowPart::new(f32::NAN), RowPart::NONE);
    assert!(RowPart::new(1.0).get() < 1.0);
    assert!(RowPart::new(7.0).get() > 0.999);
    assert!(RowPart::NONE.is_none());
    assert!(RowPart::default().is_none());
    assert!(!RowPart::new(0.01).is_none());
}

#[test]
fn rows_with_no_end_or_that_are_no_number_are_no_way_at_all() {
    assert_eq!(RowsUp::new(f32::NAN), RowsUp::new(0.0));
    assert_eq!(RowsUp::new(f32::INFINITY), RowsUp::new(0.0));
    assert_eq!(RowsUp::new(-2.5).get().to_bits(), (-2.5_f32).to_bits());
    assert!(RowsUp::new(1.0e30).get() < 1.0e8);
}

fn down(rows: f32) -> RowsDown {
    RowsUp::new(-rows).into()
}

#[test]
fn a_height_is_rows_and_a_part_and_one_nobody_could_see_is_none() {
    assert_eq!(RowsTall::new(1.3).get().to_bits(), 1.3_f32.to_bits());
    for none in [0.0, -2.0, 0.0005, f32::NAN, f32::INFINITY] {
        assert!(RowsTall::new(none).is_none(), "{none}");
    }
    assert!(!RowsTall::ROW.is_none());
}

#[test]
fn a_height_is_covered_by_its_whole_rows_and_one_for_a_part_over() {
    for (rows, covered) in [(0.0, 0), (0.4, 1), (24.0, 24), (24.0005, 24), (24.3, 25)] {
        assert_eq!(RowsTall::new(rows).covered_by(), covered, "{rows}");
    }
    assert_eq!(RowsTall::of_rows(24), RowsTall::new(24.0));
    let left = |taken| RowsTall::of_rows(24).less(RowsTall::new(taken));
    assert_eq!(left(2.5), RowsTall::new(21.5));
    assert_eq!((left(24.0), left(30.0)), (RowsTall::NONE, RowsTall::NONE));
    let tall = RowsTall::new(4.5);
    assert_eq!(tall.and(RowsTall::ROW), RowsTall::new(5.5));
    assert_eq!(tall.half(), RowsTall::new(2.25));
    for (rows, whole) in [(0.0, 0), (0.9, 0), (2.5, 2), (2.9995, 3), (3.0005, 3)] {
        assert_eq!(RowsTall::new(rows).whole_rows(), whole, "{rows}");
    }
    let grid = GridSize {
        columns: 80,
        rows: 24,
    };
    assert_eq!(grid.room(RowPart::NONE), RowsTall::of_rows(24));
    assert_eq!(grid.room(RowPart::new(0.25)), RowsTall::new(24.25));
}

#[test]
fn a_depth_is_in_one_of_the_things_stacked_there_and_so_far_into_it() {
    let tall = RowsTall::new(1.5);
    for (depth, at, into) in [
        (0.0, 0, 0.0),
        (1.25, 0, 1.25),
        (1.5, 1, 0.0),
        (3.25, 2, 0.25),
        (-0.5, 0, 0.0),
    ] {
        assert_eq!(down(depth).among(tall), (at, down(into)), "{depth}");
    }
    assert_eq!(down(2.75).among(RowsTall::ROW), (2, down(0.75)));
    assert_eq!(down(2.75).among(RowsTall::NONE), (0, RowsDown::NONE));
}

// Tenths and thirds are no floats: added and taken away again they
// come out a hair off the row. A trackpad sends such parts.
#[test]
fn a_depth_within_a_hair_of_a_row_is_at_that_row_and_one_further_is_not() {
    let row = |depth: RowsDown| depth.among(RowsTall::ROW);
    let third = 1.0 / 3.0;
    for steps in [&[0.1; 10][..], &[third; 3], &[0.5, 0.9995 - 0.5]] {
        let sum = steps
            .iter()
            .fold(RowsDown::NONE, |sum, step| sum.and(down(*step)));
        assert_eq!(row(sum), (1, RowsDown::NONE), "{steps:?}");
        let back = steps.iter().fold(sum, |sum, step| sum.less(down(*step)));
        assert_eq!(row(back), (0, RowsDown::NONE), "{steps:?} and back");
    }
    assert_eq!(row(down(0.0005)), (0, RowsDown::NONE));
    assert_eq!(row(down(0.01)), (0, down(0.01)));
    assert_eq!(row(down(0.99)), (0, down(0.99)));
    assert!(down(1.0).is_above(down(1.01)));
    assert!(!down(1.0).is_above(down(1.0005)));
    assert!(!down(1.0).is_above(RowsDown::NONE));
}

#[test]
fn as_many_rows_are_above_a_foot_as_have_their_tops_above_it() {
    let foot = RowsDown::of_rows(24);
    assert_eq!(RowsDown::NONE.rows_above(foot), 24);
    assert_eq!(down(-0.25).rows_above(foot), 25, "a part of the last");
    assert_eq!(down(1.3).rows_above(foot), 23);
    assert_eq!(foot.rows_above(foot), 0);
    assert_eq!(foot.rows_above(RowsDown::NONE), 0);
    let strips = RowsDown::of_each(2, RowsTall::new(1.5));
    assert_eq!(strips, RowsDown::of_rows(3));
}

#[test]
fn ten_tenths_of_a_row_are_one_whole_row() {
    let tenths = (0_u8..10).fold(RowsUp::NONE, |sum, _| sum.and(RowsUp::new(0.1)));
    let (rows, left) = tenths.whole();
    assert_eq!(rows, 1);
    assert!(left.get().abs() < 0.001, "{left:?}");
    let down = (0_u8..10).fold(RowsUp::NONE, |sum, _| sum.and(RowsUp::new(-0.1)));
    assert_eq!(down.whole().0, -1);
}

#[test]
fn the_whole_rows_of_a_way_are_counted_toward_none_and_the_rest_is_left_over() {
    assert_eq!(RowsUp::new(3.5).whole(), (3, RowsUp::new(0.5)));
    assert_eq!(RowsUp::new(-3.5).whole(), (-3, RowsUp::new(-0.5)));
    assert_eq!(RowsUp::new(0.75).whole(), (0, RowsUp::new(0.75)));
    assert_eq!(RowsUp::new(-0.75).whole(), (0, RowsUp::new(-0.75)));
    assert_eq!(RowsUp::new(2.0).whole(), (2, RowsUp::NONE));
    assert_eq!(RowsUp::NONE.whole(), (0, RowsUp::NONE));
}

#[test]
fn one_way_and_another_after_it_is_the_two_together() {
    assert_eq!(RowsUp::new(0.75).and(RowsUp::new(0.5)), RowsUp::new(1.25));
    assert_eq!(RowsUp::new(0.75).and(RowsUp::new(-1.0)), RowsUp::new(-0.25));
    assert_eq!(RowsUp::NONE.and(RowsUp::new(2.0)), RowsUp::new(2.0));
}

#[test]
fn a_rect_scaled_is_as_many_times_as_far_from_the_origin_and_as_large() {
    let rect = Rect::new(10.0, 20.0, 30.0, 40.0);
    assert_eq!(rect.scaled(1.5), Rect::new(15.0, 30.0, 45.0, 60.0));
    assert_eq!(rect.scaled(1.0), rect);
    assert_eq!(Point::new(3.0, 4.0).scaled(0.5), Point::new(1.5, 2.0));
}
