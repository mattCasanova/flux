//! The box around a list of views, and those views as one tree. The
//! root answers nothing. The last view is the one in front.

use flux_types::{Node, Rect};

/// The views as children of `area`. That box answers nothing. The
/// last view is the one in front.
pub(crate) fn of<T: Copy>(area: Rect, boxes: &[(T, Rect)]) -> Node<T> {
    let mut root = Node::new(area, None);
    let mut index = 0;
    while let Some(&(value, rect)) = boxes.get(index) {
        index += 1;
        root.push(shifted(area, value, rect));
    }
    root
}

/// `rect` moved into `area`, answering `value`.
const fn shifted<T: Copy>(area: Rect, value: T, rect: Rect) -> Node<T> {
    Node::new(
        Rect::new(rect.x - area.x, rect.y - area.y, rect.width, rect.height),
        Some(value),
    )
}

/// The box around every view. None when there are none.
pub(crate) fn cover<T>(boxes: &[(T, Rect)]) -> Option<Rect> {
    let mut rects = boxes.iter().map(|(_, rect)| *rect);
    let mut area = rects.next()?;
    for rect in rects {
        area = union(area, rect);
    }
    Some(area)
}

/// The box around `a` and `b`.
const fn union(a: Rect, b: Rect) -> Rect {
    let left = f32::min(a.x, b.x);
    let top = f32::min(a.y, b.y);
    let right = f32::max(a.x + a.width, b.x + b.width);
    let bottom = f32::max(a.y + a.height, b.y + b.height);
    Rect::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0))
}
