//! Which part of the completion menu a point is on. The menu and
//! the card beside it are the views. A row of the menu is in front
//! of that card. The space between them answers nothing.

use crate::renderer::Renderer;
use flux_types::{Node, Rect, num};

/// What of the completion menu a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutocompleteHit {
    /// The menu, but not one of its rows.
    Menu,
    /// A row, in the order the names are listed.
    Row(usize),
    /// The card beside the menu.
    Detail,
}

impl Renderer {
    /// What of the completion menu (`x`, `y`), in pixels, is over.
    ///
    /// The menu and the card beside it are each one view. A row's
    /// left and top edges count, and its right and bottom edges do
    /// not. Where a row and the card share a point, the row answers.
    /// Nothing is there between them, or when the menu is not up.
    #[must_use]
    pub fn autocomplete_hit(&self, x: f32, y: f32) -> Option<AutocompleteHit> {
        let menu = self.menu.rect;
        let detail = self.menu.detail_rect;
        let area = around(menu, detail)?;
        menu_tree(area, menu, self.menu.rows, detail)
            .hit(x, y)
            .copied()
    }
}

/// The menu and the card as children of the box around both. That
/// box answers nothing. The menu, and so its rows, is in front.
fn menu_tree(
    area: Rect,
    menu: Option<Rect>,
    rows: Option<(Rect, f32, usize)>,
    detail: Option<Rect>,
) -> Node<AutocompleteHit> {
    let mut root = Node::new(area, None);
    if let Some(card) = detail {
        root.push(Node::new(
            shifted(area, card),
            Some(AutocompleteHit::Detail),
        ));
    }
    if let Some(card) = menu {
        root.push(menu_view(area, card, rows));
    }
    root
}

/// The menu, in `area`, with one child for each row.
fn menu_view(area: Rect, card: Rect, rows: Option<(Rect, f32, usize)>) -> Node<AutocompleteHit> {
    let mut menu = Node::new(shifted(area, card), Some(AutocompleteHit::Menu));
    let Some((band, row_h, count)) = rows else {
        return menu;
    };
    for index in 0..count {
        let row = row_in(card, band, row_h, index);
        menu.push(Node::new(row, Some(AutocompleteHit::Row(index))));
    }
    menu
}

/// `child` inside `parent`.
const fn shifted(parent: Rect, child: Rect) -> Rect {
    Rect::new(
        child.x - parent.x,
        child.y - parent.y,
        child.width,
        child.height,
    )
}

/// Row `index` of `band`, inside `card`.
const fn row_in(card: Rect, band: Rect, row_h: f32, index: usize) -> Rect {
    let top = band.y + num::f32_from_usize(index) * row_h - card.y;
    Rect::new(band.x - card.x, top, band.width, row_h)
}

/// The box around the menu and the card. None when neither is up.
const fn around(menu: Option<Rect>, detail: Option<Rect>) -> Option<Rect> {
    match (menu, detail) {
        (Some(menu), Some(detail)) => Some(cover(menu, detail)),
        (Some(menu), None) => Some(menu),
        (None, Some(detail)) => Some(detail),
        (None, None) => None,
    }
}

/// The box around `a` and `b`.
const fn cover(a: Rect, b: Rect) -> Rect {
    let left = a.x.min(b.x);
    let top = a.y.min(b.y);
    let right = (a.x + a.width).max(b.x + b.width);
    let bottom = (a.y + a.height).max(b.y + b.height);
    Rect::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::{around, menu_tree};
    use crate::ui::popup::AutocompleteHit;
    use flux_types::Rect;

    /// A row answers before the card beside the menu. The menu's
    /// padding answers the menu. The gap between the two answers
    /// nobody. A left or top edge counts, and a right or bottom
    /// edge does not.
    #[test]
    fn a_row_is_in_front_of_the_card_beside_the_menu() {
        let menu = Rect::new(10.0, 10.0, 80.0, 60.0);
        let band = Rect::new(10.0, 20.0, 80.0, 40.0);
        let detail = Rect::new(70.0, 30.0, 50.0, 25.0);
        let area = around(Some(menu), Some(detail)).expect("the menu and its card");
        let tree = menu_tree(area, Some(menu), Some((band, 20.0, 2)), Some(detail));
        let points = [
            (10.0, 10.0),
            (10.0, 20.0),
            (10.0, 39.0),
            (10.0, 40.0),
            (89.0, 59.0),
            (10.0, 60.0),
            (10.0, 70.0),
            (90.0, 20.0),
            (70.0, 30.0),
            (70.0, 54.0),
            (100.0, 15.0),
            (90.0, 30.0),
            (119.0, 54.0),
            (120.0, 30.0),
            (9.0, 20.0),
        ];
        let mut got = Vec::new();
        for (x, y) in points {
            got.push(tree.hit(x, y).copied());
        }
        assert_eq!(
            got,
            [
                Some(AutocompleteHit::Menu),
                Some(AutocompleteHit::Row(0)),
                Some(AutocompleteHit::Row(0)),
                Some(AutocompleteHit::Row(1)),
                Some(AutocompleteHit::Row(1)),
                Some(AutocompleteHit::Menu),
                None,
                None,
                Some(AutocompleteHit::Row(0)),
                Some(AutocompleteHit::Row(1)),
                None,
                Some(AutocompleteHit::Detail),
                Some(AutocompleteHit::Detail),
                None,
                None,
            ]
        );
    }
}
