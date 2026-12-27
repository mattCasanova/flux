use flux_font::CellSize;
use flux_input::Wheel;
use flux_keys::Keyboard;
use flux_math::RowsUp;
use flux_paneframe::Spot;

use crate::constants::ROWS_A_NOTCH;

// A turn of the wheel over a pane, as one message: it is handed
// down, a method a layer, to whatever fills the pane, as what is
// typed is (`Typing`), and that alone knows what becomes of it.
//
// How far is in rows, up toward older lines. The keyboard comes
// with it for the one case where a wheel is sent to a program as
// keys (`WheelArrows`): what an arrow sends turns on the keyboard,
// and no pane keeps one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scrolling {
    pub(crate) by: RowsUp,
    pub(crate) keyboard: Keyboard,
    // Where over the pane's rows the pointer is, for a program that is
    // told of the wheel as of the mouse. None where nobody has said.
    pub(crate) over: Option<Spot>,
}

impl Scrolling {
    // What a turn of the wheel comes to over a pane whose cell is
    // `cell`, and none where it scrolls nothing: a swipe sideways,
    // as only up and down scroll a pane. Such a turn is no message
    // at all, so nothing under this is asked anything for it.
    //
    // The sign is the window's own, kept: more than none is what is
    // on screen going down, which shows the older lines above it,
    // the wheel turned up. A wheel that counts notches goes so many
    // rows a notch; one that says how far it moved, in points, goes
    // that far, which is a part of a row at a time.
    pub(crate) fn of(wheel: Wheel, cell: CellSize, keyboard: Keyboard) -> Option<Self> {
        let by = match wheel {
            Wheel::Lines { y, .. } => RowsUp::new(y * ROWS_A_NOTCH),
            Wheel::Distance { y, .. } if cell.height > 0.0 => RowsUp::new(y / cell.height),
            // A cell of no height holds no row to go by.
            Wheel::Distance { .. } => RowsUp::NONE,
        };
        (by != RowsUp::NONE).then_some(Self {
            by,
            keyboard,
            over: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use flux_font::CellSize;
    use flux_input::Wheel;
    use flux_keys::{Keyboard, OptionAsAlt};
    use flux_math::RowsUp;

    use super::Scrolling;

    const CELL: CellSize = CellSize {
        width: 8.0,
        height: 16.0,
    };

    fn rows(wheel: Wheel, cell: CellSize) -> Option<RowsUp> {
        Scrolling::of(wheel, cell, Keyboard::Mac(OptionAsAlt::Neither))
            .map(|scrolling| scrolling.by)
    }

    // No public test can hand the router a cell of no height: its
    // measurers all have one.
    #[test]
    fn a_distance_over_a_cell_of_no_height_scrolls_nothing() {
        let flat = CellSize {
            width: 8.0,
            height: 0.0,
        };
        assert_eq!(rows(Wheel::Distance { x: 0.0, y: 40.0 }, flat), None);
        assert_eq!(
            rows(Wheel::Lines { x: 0.0, y: 2.0 }, flat),
            Some(RowsUp::new(2.0)),
            "a notch is a row whatever the cell"
        );
    }

    #[test]
    fn a_turn_of_no_rows_up_or_down_is_no_scrolling() {
        assert_eq!(rows(Wheel::Lines { x: 5.0, y: 0.0 }, CELL), None);
        assert_eq!(rows(Wheel::Distance { x: 64.0, y: 0.0 }, CELL), None);
        assert_eq!(
            rows(Wheel::Distance { x: 64.0, y: 4.0 }, CELL),
            Some(RowsUp::new(0.25)),
            "what it moved up is scrolled, and what it moved sideways is not"
        );
    }
}
