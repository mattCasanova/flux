use crate::constants::{MOST_ROW_PART, MOST_ROWS, NEAR_A_ROW};
use crate::num::floor_isize;

// A part of one row of a terminal: from none of it to just under
// all of it. A view scrolled between two rows has this much of its
// first row off its top.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct RowPart(f32);

impl RowPart {
    pub const NONE: Self = Self(0.0);

    // Held to what a part can be: under none, or not a number, is
    // none, and a whole row or more is as near a whole row as an
    // f32 says.
    #[must_use]
    pub const fn new(part: f32) -> Self {
        if part.is_nan() {
            return Self::NONE;
        }
        Self(part.clamp(0.0, MOST_ROW_PART))
    }

    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    #[must_use]
    pub const fn is_none(self) -> bool {
        self.0 <= 0.0
    }
}

// How far a view is scrolled, in rows, and which way: toward older
// lines where it is more than none, toward newer where it is less.
// It need not be whole: a trackpad moves a part of a row at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct RowsUp(f32);

impl RowsUp {
    pub const NONE: Self = Self(0.0);

    // Not a number, or without end, is no way at all; more rows
    // than any terminal keeps is that many.
    #[must_use]
    pub const fn new(rows: f32) -> Self {
        if rows.is_finite() {
            Self(rows.clamp(-MOST_ROWS, MOST_ROWS))
        } else {
            Self(0.0)
        }
    }

    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    // This far, and `more` after it.
    #[must_use]
    pub const fn and(self, more: Self) -> Self {
        Self::new(self.0 + more.0)
    }

    // The whole rows of it, counted toward none, so three and a
    // half rows down are three down; and what is left over, under
    // a row, the same way. For whoever can only go whole rows, and
    // keeps the rest for the next time. Ten tenths of a row add up
    // to a hair under one in an f32: a hair under a whole row is
    // the whole row here, and what is left over is then a hair the
    // other way.
    #[must_use]
    pub fn whole(self) -> (isize, Self) {
        let whole = (self.0 + NEAR_A_ROW.copysign(self.0)).trunc();
        (floor_isize(whole), Self(self.0 - whole))
    }

    // Where a view is once it has gone this far, from a row with
    // `part` of it off the view's top: the row then at its top,
    // counted in whole rows down from that one, so under none where
    // it is above, and the part of it then off the top.
    //
    // Parts of a row do not add up in an f32: a tenth up three
    // times and three tenths down leaves a hair of the row above
    // in view, where it should leave none. So a view within a hair
    // of a whole row (`NEAR_A_ROW`) is at that row, with none of it
    // off: no view is left a hair off a row, which nobody could
    // see and which would still be a view between two rows.
    #[must_use]
    pub fn applied_to(self, part: RowPart) -> (isize, RowPart) {
        let at = part.get() - self.0;
        let whole = at.floor();
        let left = at - whole;
        if left >= 1.0 - NEAR_A_ROW {
            return (floor_isize(whole).saturating_add(1), RowPart::NONE);
        }
        if left <= NEAR_A_ROW {
            return (floor_isize(whole), RowPart::NONE);
        }
        (floor_isize(whole), RowPart::new(left))
    }
}
