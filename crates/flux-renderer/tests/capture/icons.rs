use flux_color::Color;
use flux_drawlist::{DrawList, Icon};
use flux_math::Rect;

use crate::helpers::{RED, WHITE, capture};

// Lucide's panel-left at 24 pixels, one pixel a unit: a box from 3
// to 21 with a line down it at 9, here from (20, 10).
#[test]
fn an_icon_is_drawn_in_its_color_inside_its_square() {
    let mut list = DrawList::new();
    list.icon(
        Icon::PanelLeft,
        Rect::new(20.0, 10.0, 24.0, 24.0),
        Color::new(1.0, 0.0, 0.0, 1.0),
    );
    let Some(frame) = capture(64, 44, &list) else {
        return;
    };
    assert_eq!(frame.pixel(20 + 9, 10 + 12), Some(RED), "the line down");
    assert_eq!(frame.pixel(20 + 15, 10 + 12), Some(WHITE), "inside the box");
    let outside = (0..44)
        .flat_map(|y| (0..64).map(move |x| (x, y)))
        .filter(|&(x, y)| !(20..44).contains(&x) || !(10..34).contains(&y))
        .filter(|&(x, y)| frame.pixel(x, y) != Some(WHITE))
        .count();
    assert_eq!(outside, 0, "pixels drawn outside the icon's square");
}
