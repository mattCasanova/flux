use flux_math::RowPart;

use crate::place::Place;

// Where the top of a view is: the place its first row starts at,
// and how much of that row is off the view's top, for a view
// scrolled to between two rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewTop {
    place: Place,
    part: RowPart,
}

impl ViewTop {
    // With none of the row off the top.
    #[must_use]
    pub const fn at(place: Place) -> Self {
        Self::new(place, RowPart::NONE)
    }

    pub(crate) const fn new(place: Place, part: RowPart) -> Self {
        Self { place, part }
    }

    #[must_use]
    pub const fn place(self) -> Place {
        self.place
    }

    #[must_use]
    pub const fn part(self) -> RowPart {
        self.part
    }
}
