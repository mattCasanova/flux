use std::ops::Range;

use flux_math::Rect;

use super::draw::MenuView;
use super::{MenuKind, MenuRow};
use crate::constants::{LINE, MENU_PART_GAP};

// The parts a thing's menu is in, and the line between two of them.
impl MenuView<'_> {
    // How many lines between parts are over each row in view.
    pub(super) fn parts_over(self, top: usize, in_view: usize) -> Vec<usize> {
        (top..top + in_view)
            .map(|index| self.parts_after(top..index + 1))
            .collect()
    }

    // Each in the middle of the room over the row that starts a part.
    pub(super) fn lines_between(self, rows: &[(usize, Rect, MenuRow)]) -> Vec<Rect> {
        let over = f32::midpoint(MENU_PART_GAP, LINE);
        let starts = rows.iter().skip(1);
        let starts = starts.filter(|(index, ..)| self.starts_a_part(*index));
        starts
            .map(|(_, place, _)| {
                let down = (place.origin.y - over).round();
                Rect::new(place.origin.x, down, place.size.width, LINE)
            })
            .collect()
    }

    // Only a thing's menu has parts: the other lists are long, and of one.
    fn starts_a_part(self, index: usize) -> bool {
        matches!(self.open.kind, MenuKind::OfAThing) && self.open.rows.starts_a_part(index)
    }

    // How many of these rows start a part, the first of them aside: it has
    // no row over it for a line to lie between.
    pub(super) fn parts_after(self, rows: Range<usize>) -> usize {
        if !matches!(self.open.kind, MenuKind::OfAThing) {
            return 0;
        }
        rows.skip(1)
            .filter(|index| self.starts_a_part(*index))
            .count()
    }
}
