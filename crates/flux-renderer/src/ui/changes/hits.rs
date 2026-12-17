//! What a column, as last drawn, holds: its cells, its rect, and the
//! place of each thing on it that can be pressed, noted as it was
//! drawn. A hit is answered from these places, so it says what is on
//! screen, not what the view asked for.

use super::ChangesHit;
use crate::core::CellInstance;
use crate::ui::kit::contains;
use flux_types::Rect;

/// One surface's column as last drawn.
pub(crate) struct Drawn {
    /// Its cells, painted over the panes.
    pub(crate) instances: Vec<CellInstance>,
    /// The rect it was drawn in.
    pub(crate) rect: Rect,
    /// What can be pressed, and where, in the order drawn: a later
    /// place lies over an earlier one.
    pub(crate) hits: Vec<(Rect, ChangesHit)>,
}

impl Drawn {
    /// What the point (`x`, `y`) is over: outside the rect, nothing
    /// there is; inside, the last place drawn that holds it, else the
    /// column itself. A place holds its left and top edges, not its
    /// right and bottom ones.
    pub(crate) fn hit(&self, x: f32, y: f32) -> ChangesHit {
        if !contains(&self.rect, x, y) {
            return ChangesHit::Outside;
        }
        match self
            .hits
            .iter()
            .rev()
            .find(|(rect, _)| contains(rect, x, y))
        {
            Some((_, hit)) => *hit,
            None => ChangesHit::Column,
        }
    }
}

/// The card a hit is on, if it is on one.
pub(super) const fn card_of(hit: ChangesHit) -> Option<usize> {
    match hit {
        ChangesHit::Header(card)
        | ChangesHit::Chevron(card)
        | ChangesHit::Open(card)
        | ChangesHit::CopyPath(card)
        | ChangesHit::Line(card, _) => Some(card),
        ChangesHit::Outside | ChangesHit::Column => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(hits: Vec<(Rect, ChangesHit)>) -> Drawn {
        Drawn {
            instances: Vec::new(),
            rect: Rect::new(100.0, 50.0, 300.0, 200.0),
            hits,
        }
    }

    #[test]
    fn a_point_is_over_the_last_place_drawn_that_holds_it() {
        let row = Rect::new(110.0, 60.0, 280.0, 20.0);
        let button = Rect::new(300.0, 60.0, 20.0, 20.0);
        let column = drawn(vec![
            (row, ChangesHit::Header(4)),
            (button, ChangesHit::Open(4)),
        ]);
        assert_eq!(column.hit(300.0, 60.0), ChangesHit::Open(4));
        assert_eq!(column.hit(319.5, 79.5), ChangesHit::Open(4));
        assert_eq!(
            column.hit(320.0, 70.0),
            ChangesHit::Header(4),
            "its right edge"
        );
        assert_eq!(column.hit(299.5, 70.0), ChangesHit::Header(4));
        assert_eq!(
            column.hit(200.0, 80.0),
            ChangesHit::Column,
            "the row's foot"
        );
        assert_eq!(column.hit(105.0, 70.0), ChangesHit::Column, "the pad");
    }

    #[test]
    fn nothing_outside_the_rect_is_on_the_column() {
        // A place that reaches past the rect is cut at its edge.
        let column = drawn(vec![(
            Rect::new(0.0, 0.0, 1000.0, 1000.0),
            ChangesHit::Line(1, 2),
        )]);
        assert_eq!(column.hit(100.0, 50.0), ChangesHit::Line(1, 2));
        assert_eq!(column.hit(99.5, 60.0), ChangesHit::Outside);
        assert_eq!(column.hit(400.0, 60.0), ChangesHit::Outside);
        assert_eq!(column.hit(200.0, 250.0), ChangesHit::Outside);
        assert_eq!(column.hit(200.0, 49.5), ChangesHit::Outside);
    }

    #[test]
    fn a_hit_names_its_card() {
        assert_eq!(card_of(ChangesHit::Line(3, 9)), Some(3));
        assert_eq!(card_of(ChangesHit::CopyPath(2)), Some(2));
        assert_eq!(card_of(ChangesHit::Chevron(1)), Some(1));
        assert_eq!(card_of(ChangesHit::Open(5)), Some(5));
        assert_eq!(card_of(ChangesHit::Header(0)), Some(0));
        assert_eq!(card_of(ChangesHit::Column), None);
        assert_eq!(card_of(ChangesHit::Outside), None);
    }
}
