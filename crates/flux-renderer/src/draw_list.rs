use crate::color::Color;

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Quad {
    pub(crate) rect: Rect,
    pub(crate) color: Color,
}

// Drawn in the order added: a later rect covers an earlier one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawList {
    quads: Vec<Quad>,
}

impl DrawList {
    #[must_use]
    pub const fn new() -> Self {
        Self { quads: Vec::new() }
    }

    pub fn rect(&mut self, rect: Rect, color: Color) {
        self.quads.push(Quad { rect, color });
    }

    // What a view drew, for its tests.
    pub fn rects(&self) -> impl ExactSizeIterator<Item = (Rect, Color)> + '_ {
        self.quads.iter().map(|quad| (quad.rect, quad.color))
    }

    pub(crate) fn quads(&self) -> &[Quad] {
        &self.quads
    }
}

#[cfg(test)]
mod tests {
    use super::{DrawList, Quad, Rect};
    use crate::color::Color;

    #[test]
    fn rects_keep_the_order_they_were_added_in() {
        let mut list = DrawList::new();
        let back = Rect::new(0.0, 0.0, 100.0, 100.0);
        let front = Rect::new(10.0, 10.0, 20.0, 20.0);
        list.rect(back, Color::WHITE);
        list.rect(front, Color::new(1.0, 0.0, 0.0, 1.0));
        assert_eq!(
            list.quads(),
            [
                Quad {
                    rect: back,
                    color: Color::WHITE,
                },
                Quad {
                    rect: front,
                    color: Color::new(1.0, 0.0, 0.0, 1.0),
                },
            ]
        );
    }

    #[test]
    fn rects_read_back_what_was_added() {
        let mut list = DrawList::new();
        let rect = Rect::new(1.0, 2.0, 3.0, 4.0);
        list.rect(rect, Color::WHITE);
        assert_eq!(list.rects().collect::<Vec<_>>(), [(rect, Color::WHITE)]);
    }
}
