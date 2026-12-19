use crate::color::Color;
use crate::font::Font;
use crate::icons::Icon;

// In pixels, from the window's top left; y grows downward.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

// One line, from (x, y): the top left of its line box, not its baseline.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub content: String,
    pub x: f32,
    pub y: f32,
    pub font: Font,
    pub color: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    Rect {
        rect: Rect,
        color: Color,
    },
    Text(Text),
    Icon {
        icon: Icon,
        rect: Rect,
        color: Color,
    },
}

// Drawn in the order added: a later item covers an earlier one, text
// and rects alike.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawList {
    items: Vec<Item>,
}

impl DrawList {
    #[must_use]
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn rect(&mut self, rect: Rect, color: Color) {
        self.items.push(Item::Rect { rect, color });
    }

    pub fn text(&mut self, text: Text) {
        self.items.push(Item::Text(text));
    }

    // Drawn in the largest square that fits the rect, in its middle.
    pub fn icon(&mut self, icon: Icon, rect: Rect, color: Color) {
        self.items.push(Item::Icon { icon, rect, color });
    }

    // What a view drew, for its tests.
    pub fn rects(&self) -> impl Iterator<Item = (Rect, Color)> + '_ {
        self.items.iter().filter_map(|item| match item {
            Item::Rect { rect, color } => Some((*rect, *color)),
            Item::Text(_) | Item::Icon { .. } => None,
        })
    }

    pub fn texts(&self) -> impl Iterator<Item = &Text> + '_ {
        self.items.iter().filter_map(|item| match item {
            Item::Text(text) => Some(text),
            Item::Rect { .. } | Item::Icon { .. } => None,
        })
    }

    pub fn icons(&self) -> impl Iterator<Item = (Icon, Rect, Color)> + '_ {
        self.items.iter().filter_map(|item| match item {
            Item::Icon { icon, rect, color } => Some((*icon, *rect, *color)),
            Item::Rect { .. } | Item::Text(_) => None,
        })
    }

    pub(crate) fn items(&self) -> &[Item] {
        &self.items
    }
}

#[cfg(test)]
mod tests {
    use super::{DrawList, Item, Rect, Text};
    use crate::color::Color;
    use crate::font::{Font, Weight};

    const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);

    fn label(content: &str) -> Text {
        Text {
            content: content.to_owned(),
            x: 4.0,
            y: 8.0,
            font: Font {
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
                },
                Item::Text(label("over the back")),
                Item::Rect {
                    rect: front,
                    color: RED,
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
}
