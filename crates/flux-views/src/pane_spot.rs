use flux_math::RowsDown;
use flux_paneframe::Spot;

// Where in a pane a point is, for whoever selects with the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PaneSpot {
    Output(OutputSpot),
    // In its box, at the byte of the text nearest to it.
    Box(usize),
}

// In what a pane shows of its shell, or the nearest to it there is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputSpot {
    pub(crate) down: RowsDown,
    // The column it is on, and the one its nearest edge of that begins.
    pub(crate) on: u16,
    pub(crate) between: u16,
    pub(crate) over: f32,
}

impl OutputSpot {
    // How many rows over the pane's top it is, and less than none under the
    // foot of its rows.
    #[must_use]
    pub const fn over(self) -> f32 {
        self.over
    }

    // The cell it is on.
    #[must_use]
    pub const fn on(self) -> Spot {
        Spot {
            down: self.down,
            column: self.on,
        }
    }

    // The nearest place between two cells.
    #[must_use]
    pub const fn between(self) -> Spot {
        Spot {
            down: self.down,
            column: self.between,
        }
    }
}
