use flux_math::Rect;

use crate::constants::SIDEWAYS_COST;
use crate::pane::PaneId;

// A way to move the focus from the pane that has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Toward {
    Left,
    Right,
    Up,
    Down,
}

// The old Flux's: of the panes whose middle lies that way from the
// middle of `from`, the nearest, a step sideways counting double. Of
// two as near, the first in order. None when no pane lies that way.
pub(crate) fn nearest(places: &[(PaneId, Rect)], from: PaneId, toward: Toward) -> Option<PaneId> {
    let (_, here) = places.iter().find(|(id, _)| *id == from)?;
    let (from_x, from_y) = middle(*here);
    let mut best: Option<(f32, PaneId)> = None;
    for (id, place) in places {
        if *id == from {
            continue;
        }
        let (x, y) = middle(*place);
        let (right, down) = (x - from_x, y - from_y);
        let (along, sideways) = match toward {
            Toward::Left => (-right, down.abs()),
            Toward::Right => (right, down.abs()),
            Toward::Up => (-down, right.abs()),
            Toward::Down => (down, right.abs()),
        };
        if along <= 0.0 {
            continue;
        }
        let far = sideways.mul_add(SIDEWAYS_COST, along);
        if best.is_none_or(|(least, _)| far < least) {
            best = Some((far, *id));
        }
    }
    best.map(|(_, id)| id)
}

fn middle(place: Rect) -> (f32, f32) {
    (
        place.origin.x + place.size.width / 2.0,
        place.origin.y + place.size.height / 2.0,
    )
}

#[cfg(test)]
mod tests {
    use flux_math::Rect;

    use super::{Toward, nearest};
    use crate::pane::PaneId;

    const HOME: Rect = at(0.0, 0.0);

    // A pane 100 by 100 with its corner at (`x`, `y`).
    const fn at(x: f32, y: f32) -> Rect {
        Rect::new(x, y, 100.0, 100.0)
    }

    // Where the focus goes from the first of `rects`, by its place
    // among them.
    fn from_the_first(rects: &[Rect], toward: Toward) -> Option<usize> {
        let places: Vec<(PaneId, Rect)> = rects
            .iter()
            .zip(0_u64..)
            .map(|(rect, id)| (PaneId(id), *rect))
            .collect();
        let found = nearest(&places, PaneId(0), toward)?;
        places.iter().position(|(id, _)| *id == found)
    }

    // The old Flux's cases, one by one.
    #[test]
    fn the_focus_moves_to_the_nearest_pane_in_the_direction_asked() {
        let cases: [(&[Rect], Toward, Option<usize>, &str); 10] = [
            (
                &[HOME, at(120.0, 100.0), at(200.0, 0.0)],
                Toward::Right,
                Some(2),
                "straight ahead and further beats nearer but off to the side",
            ),
            (
                &[HOME, at(200.0, -50.0), at(300.0, 0.0)],
                Toward::Right,
                Some(1),
                "equally near: the first in order",
            ),
            (
                &[HOME, at(200.0, 0.0), at(100.0, 30.0)],
                Toward::Right,
                Some(2),
                "a little to the side and near beats straight ahead and far",
            ),
            (
                &[HOME, at(100.0, 60.0), at(200.0, 0.0)],
                Toward::Right,
                Some(2),
                "more to the side: twice the step sideways now costs more",
            ),
            (
                &[HOME, at(200.0, 0.0)],
                Toward::Left,
                None,
                "nothing lies that way",
            ),
            (
                &[HOME, at(0.0, -200.0)],
                Toward::Right,
                None,
                "nothing lies that way",
            ),
            (
                &[HOME, at(0.0, 200.0)],
                Toward::Up,
                None,
                "nothing lies that way",
            ),
            (
                &[HOME, at(100.0, -300.0)],
                Toward::Right,
                Some(1),
                "that way, however far to the side",
            ),
            (&[at(200.0, 0.0), HOME], Toward::Left, Some(1), "left"),
            (&[at(0.0, 200.0), HOME], Toward::Up, Some(1), "up"),
        ];
        for (rects, toward, wanted, why) in cases {
            assert_eq!(from_the_first(rects, toward), wanted, "{why}");
        }
    }

    // A wide pane's middle lies right of a narrow one's that starts
    // further right, and so for tall and short.
    #[test]
    fn a_panes_place_is_its_middle_not_its_corner() {
        let wide = Rect::new(0.0, 0.0, 400.0, 100.0);
        let tall = Rect::new(0.0, 0.0, 100.0, 400.0);
        let cases: [(&[Rect], Toward); 4] = [
            (&[wide, Rect::new(100.0, 200.0, 20.0, 100.0)], Toward::Left),
            (&[HOME, Rect::new(60.0, 200.0, 20.0, 100.0)], Toward::Right),
            (&[tall, Rect::new(200.0, 100.0, 100.0, 20.0)], Toward::Up),
            (&[HOME, Rect::new(200.0, 60.0, 100.0, 20.0)], Toward::Down),
        ];
        for (rects, toward) in cases {
            assert_eq!(from_the_first(rects, toward), Some(1), "{toward:?}");
        }
    }

    #[test]
    fn a_pane_alone_or_one_that_is_not_there_has_no_neighbor_any_way() {
        let places = [(PaneId(0), HOME)];
        for toward in [Toward::Left, Toward::Right, Toward::Up, Toward::Down] {
            assert_eq!(nearest(&places, PaneId(0), toward), None);
            assert_eq!(nearest(&places, PaneId(9), toward), None);
        }
    }
}
