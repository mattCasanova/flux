// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_math::num::{
    f32_from_f64, f32_from_i32, f32_from_u8, f32_from_u32, floor_u16, nearest_u8, usize_from_u32,
    whole_i64, whole_pixels,
};
use flux_math::{Padding, Point, Rect, Scale};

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
