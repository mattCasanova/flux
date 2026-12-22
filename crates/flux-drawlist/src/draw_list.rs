use flux_color::Color;
use flux_font::Font;
use flux_math::{Point, Rect};

use crate::icon::Icon;

// One line. Its origin is the top left of its line box, not its
// baseline.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub content: String,
    pub origin: Point,
    pub font: Font,
    pub color: Color,
}

// A line just inside a box's edge, following its corners.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub width: f32,
    pub color: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Rect {
        rect: Rect,
        color: Color,
        radius: f32,
        outline: Option<Outline>,
    },
    Text(Text),
    Icon {
        icon: Icon,
        rect: Rect,
        color: Color,
    },
}

// In points, drawn in the order added: a later item covers an earlier
// one, text and rects alike.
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
        self.outlined(rect, 0.0, color, None);
    }

    // A radius past half the rect's shorter side stops there: a
    // square becomes a disc, a longer rect a pill.
    pub fn rounded(&mut self, rect: Rect, radius: f32, color: Color) {
        self.outlined(rect, radius, color, None);
    }

    pub fn outlined(&mut self, rect: Rect, radius: f32, color: Color, outline: Option<Outline>) {
        self.items.push(Item::Rect {
            rect,
            color,
            radius,
            outline,
        });
    }

    pub fn text(&mut self, text: Text) {
        self.items.push(Item::Text(text));
    }

    // Drawn in the largest square that fits the rect, in its middle.
    pub fn icon(&mut self, icon: Icon, rect: Rect, color: Color) {
        self.items.push(Item::Icon { icon, rect, color });
    }

    // What a view drew, for its tests. Every rect, square or not.
    pub fn rects(&self) -> impl Iterator<Item = (Rect, Color)> + '_ {
        self.items.iter().filter_map(|item| match item {
            Item::Rect { rect, color, .. } => Some((*rect, *color)),
            Item::Text(_) | Item::Icon { .. } => None,
        })
    }

    // Only the rects with round corners or an outline, with both.
    pub fn shaped(&self) -> impl Iterator<Item = (Rect, f32, Option<Outline>)> + '_ {
        self.items.iter().filter_map(|item| match item {
            Item::Rect {
                rect,
                radius,
                outline,
                ..
            } if *radius > 0.0 || outline.is_some() => Some((*rect, *radius, *outline)),
            Item::Rect { .. } | Item::Text(_) | Item::Icon { .. } => None,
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

    #[must_use]
    pub fn items(&self) -> &[Item] {
        &self.items
    }
}
