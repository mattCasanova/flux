use flux_color::Color;
use flux_drawlist::{DrawList, Text};
use flux_math::{PixelSize, Rect, Scale};

use crate::helpers::{RED, capture, capture_at, dark_pixels, word};

#[test]
fn text_is_drawn_inside_its_line_and_nowhere_else() {
    let mut list = DrawList::new();
    list.text(word("Flux"));
    let Some(frame) = capture(200, 60, &list) else {
        return;
    };
    let line = 10 + 31;
    assert!(
        dark_pixels(&frame, 10..120, 10..line) > 20,
        "no letters drawn"
    );
    assert_eq!(dark_pixels(&frame, 0..200, 0..10), 0, "above the line");
    assert_eq!(dark_pixels(&frame, 0..200, line..60), 0, "below the line");
    assert_eq!(dark_pixels(&frame, 0..9, 0..60), 0, "left of the text");
}

#[test]
fn a_rect_added_after_text_covers_it() {
    let mut list = DrawList::new();
    list.text(word("Flux"));
    list.rect(Rect::new(0.0, 0.0, 200.0, 60.0), Color::WHITE);
    let Some(frame) = capture(200, 60, &list) else {
        return;
    };
    assert_eq!(dark_pixels(&frame, 0..200, 0..60), 0);
}

#[test]
fn text_added_after_a_rect_is_drawn_over_it() {
    let mut list = DrawList::new();
    list.rect(
        Rect::new(0.0, 0.0, 200.0, 60.0),
        Color::new(1.0, 0.0, 0.0, 1.0),
    );
    list.text(Text {
        color: Color::new(0.0, 0.0, 1.0, 1.0),
        ..word("Flux")
    });
    let Some(frame) = capture(200, 60, &list) else {
        return;
    };
    let blue = (10..120)
        .flat_map(|x| (10..41).map(move |y| (x, y)))
        .filter(|&(x, y)| frame.pixel(x, y) == Some([0, 0, 255, 255]))
        .count();
    assert!(blue > 10, "the letters' insides are pure blue");
    assert_eq!(frame.pixel(150, 55), Some(RED));
}

// Every Mac has a color emoji font; another system may have none.
#[cfg(target_os = "macos")]
#[test]
fn an_emoji_keeps_its_own_colors_whatever_the_texts_color() {
    use flux_font::{Font, Weight};

    let mut list = DrawList::new();
    list.text(Text {
        font: Font::ui(32.0, Weight::Regular),
        ..word("🍎")
    });
    let Some(frame) = capture(200, 60, &list) else {
        return;
    };
    let red = (0..60)
        .flat_map(|y| (0..200).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            frame
                .pixel(x, y)
                .is_some_and(|[red, green, blue, _]| red > 180 && green < 120 && blue < 120)
        })
        .count();
    assert!(
        red > 100,
        "only {red} red pixels in a red apple drawn in black"
    );
}

#[test]
fn on_retina_text_is_drawn_twice_as_tall() {
    let mut list = DrawList::new();
    list.text(word("Flux"));
    let size = PixelSize {
        width: 400,
        height: 120,
    };
    let Some(frame) = capture_at(Scale(2.0), size, &list) else {
        return;
    };
    let rows: Vec<u32> = (0..120)
        .filter(|&y| dark_pixels(&frame, 0..400, y..y + 1) > 0)
        .collect();
    let (Some(&top), Some(&bottom)) = (rows.first(), rows.last()) else {
        panic!("no text drawn");
    };
    assert!(top >= 20, "the text starts at 10 points, 20 pixels: {top}");
    assert!(
        bottom - top > 24,
        "24-point letters are over 24 pixels tall: {top}..{bottom}"
    );
}
