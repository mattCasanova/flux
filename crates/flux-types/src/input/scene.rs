//! A view is data. It sits somewhere inside its parent, it may say
//! what a click on it means, and it holds its children. The renderer
//! draws the values. This only answers which view a point landed on.

use super::super::Rect;

/// One view in a parent. `rect` is inside the parent, not the window:
/// its origin is the parent's top-left. The last child is the one in
/// front.
#[derive(Debug, Clone, PartialEq)]
pub struct Node<T> {
    /// Where this view sits inside its parent, in pixels.
    pub rect: Rect,
    /// What a click here means when no child takes it.
    pub reply: Option<T>,
    /// The views this one holds, back to front.
    pub children: Vec<Self>,
}

impl<T> Node<T> {
    /// A view at `rect` inside its parent, with nothing in it yet.
    #[must_use]
    pub const fn new(rect: Rect, reply: Option<T>) -> Self {
        Self {
            rect,
            reply,
            children: Vec::new(),
        }
    }

    /// Put `child` in front of the children already here.
    pub fn push(&mut self, child: Self) {
        self.children.push(child);
    }

    /// The reply of the front child that holds (`x`, `y`), or this
    /// view's own reply. `None` when the point is outside this view.
    ///
    /// (`x`, `y`) is in the same coordinates as [`Self::rect`]: for a
    /// root, the window; for a child, its parent. A child is asked
    /// with the point moved into this view.
    #[must_use]
    pub fn hit(&self, x: f32, y: f32) -> Option<&T> {
        if !holds(self.rect, x, y) {
            return None;
        }
        let (local_x, local_y) = (x - self.rect.x, y - self.rect.y);
        for child in self.children.iter().rev() {
            if let Some(found) = child.hit(local_x, local_y) {
                return Some(found);
            }
        }
        self.reply.as_ref()
    }
}

/// Whether (`x`, `y`) is inside `rect`. The left and top edges count.
/// The right and bottom edges do not.
fn holds(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a click means in the test scene.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Pick {
        Group,
        Tab(u64),
        Close,
    }

    /// A group at (10, 10), a tab inside it, and that tab's close
    /// button in front of the tab.
    fn group() -> Node<Pick> {
        let mut tab = Node::new(Rect::new(0.0, 20.0, 80.0, 24.0), Some(Pick::Tab(6)));
        tab.push(Node::new(
            Rect::new(60.0, 4.0, 16.0, 16.0),
            Some(Pick::Close),
        ));
        let mut group = Node::new(Rect::new(10.0, 10.0, 100.0, 80.0), Some(Pick::Group));
        group.push(tab);
        group
    }

    #[test]
    fn a_click_on_a_child_is_the_childs() {
        let group = group();
        assert_eq!(group.hit(20.0, 40.0), Some(&Pick::Tab(6)));
    }

    #[test]
    fn a_click_on_a_grandchild_is_the_grandchilds() {
        let group = group();
        assert_eq!(group.hit(76.0, 36.0), Some(&Pick::Close));
    }

    #[test]
    fn a_click_on_empty_padding_is_the_parents() {
        let group = group();
        assert_eq!(group.hit(20.0, 16.0), Some(&Pick::Group));
    }

    #[test]
    fn a_click_outside_the_root_is_nobody() {
        let group = group();
        assert_eq!(group.hit(0.0, 0.0), None);
        assert_eq!(group.hit(110.0, 50.0), None);
    }

    #[test]
    fn the_child_in_front_takes_a_shared_point() {
        let mut root = Node::new(Rect::new(0.0, 0.0, 40.0, 40.0), Some(Pick::Group));
        root.push(Node::new(
            Rect::new(0.0, 0.0, 20.0, 20.0),
            Some(Pick::Tab(1)),
        ));
        root.push(Node::new(
            Rect::new(10.0, 10.0, 20.0, 20.0),
            Some(Pick::Tab(2)),
        ));
        assert_eq!(root.hit(12.0, 12.0), Some(&Pick::Tab(2)));
        assert_eq!(root.hit(4.0, 4.0), Some(&Pick::Tab(1)));
    }
}
