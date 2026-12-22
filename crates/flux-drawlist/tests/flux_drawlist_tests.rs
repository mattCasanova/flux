// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_color::Color;
use flux_drawlist::{DrawList, Item, Outline, Text};
use flux_font::{Face, Font, Weight};
use flux_math::{Point, Rect};

const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);

fn label(content: &str) -> Text {
    Text {
        content: content.to_owned(),
        origin: Point::new(4.0, 8.0),
        font: Font {
            face: Face::Ui,
            size: 13.0,
            weight: Weight::Regular,
        },
        color: Color::WHITE,
    }
}

#[test]
fn rects_and_text_keep_the_order_they_were_added_in() {
    let mut list = DrawList::new();
    let back = Rect::new(0.0, 0.0, 100.0, 100.0);
    let front = Rect::new(10.0, 10.0, 20.0, 20.0);
    list.rect(back, Color::WHITE);
    list.text(label("over the back"));
    list.rect(front, RED);
    assert_eq!(
        list.items(),
        [
            Item::Rect {
                rect: back,
                color: Color::WHITE,
                radius: 0.0,
                outline: None,
            },
            Item::Text(label("over the back")),
            Item::Rect {
                rect: front,
                color: RED,
                radius: 0.0,
                outline: None,
            },
        ]
    );
}

#[test]
fn rects_and_texts_read_back_apart() {
    let mut list = DrawList::new();
    let rect = Rect::new(1.0, 2.0, 3.0, 4.0);
    list.rect(rect, Color::WHITE);
    list.text(label("flux"));
    assert_eq!(list.rects().collect::<Vec<_>>(), [(rect, Color::WHITE)]);
    assert_eq!(list.texts().collect::<Vec<_>>(), [&label("flux")]);
}

#[test]
fn rects_with_round_corners_or_an_outline_read_back_with_both() {
    let mut list = DrawList::new();
    let square = Rect::new(0.0, 0.0, 10.0, 10.0);
    let round = Rect::new(20.0, 0.0, 10.0, 10.0);
    let lined = Rect::new(40.0, 0.0, 10.0, 10.0);
    let line = Outline {
        width: 1.0,
        color: RED,
    };
    list.rect(square, Color::WHITE);
    list.rounded(round, 4.0, Color::WHITE);
    list.outlined(lined, 0.0, Color::WHITE, Some(line));
    assert_eq!(
        list.shaped().collect::<Vec<_>>(),
        [(round, 4.0, None), (lined, 0.0, Some(line))]
    );
    assert_eq!(list.rects().count(), 3);
}
