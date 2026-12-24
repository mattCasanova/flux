use crate::constants::{MOST_ROW_PART, MOST_ROWS, NEAR_A_ROW};
use crate::num::{
    ceil_usize, f32_from_f64, f64_from_f32, f64_from_usize, floor_isize, floor_usize,
};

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
}

// How tall a pane, or a thing among its rows, is, in rows: a strip of
// Flux's own, 22 points tall, is so many rows and a part of one. One
// too short to be seen is none.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct RowsTall(f32);

impl RowsTall {
    pub const NONE: Self = Self(0.0);
    pub const ROW: Self = Self(1.0);

    #[must_use]
    pub const fn new(rows: f32) -> Self {
        if rows.is_finite() && rows > NEAR_A_ROW {
            Self(rows.min(MOST_ROWS))
        } else {
            Self::NONE
        }
    }

    #[must_use]
    pub const fn of_rows(rows: usize) -> Self {
        Self::new(f32_from_f64(f64_from_usize(rows)))
    }

    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    #[must_use]
    pub const fn is_none(self) -> bool {
        self.0 <= 0.0
    }

    // What is left of it once so much is taken, which is none where that
    // is all of it.
    #[must_use]
    pub const fn less(self, taken: Self) -> Self {
        Self::new(self.0 - taken.0)
    }

    #[must_use]
    pub const fn and(self, more: Self) -> Self {
        Self::new(self.0 + more.0)
    }

    #[must_use]
    pub const fn half(self) -> Self {
        Self::new(self.0 / 2.0)
    }

    // How many whole rows one under another it holds.
    #[must_use]
    pub fn whole_rows(self) -> usize {
        RowsDown::from(self).among(Self::ROW).0
    }

    // How many rows one under another cover it.
    #[must_use]
    pub fn covered_by(self) -> usize {
        RowsDown::NONE.rows_above(self.into())
    }
}

// How far down from a view's top, or from the top of what it is a
// view of, in rows. Less than none is above it.
//
// Rows, parts of rows and strips are added up in it. Tenths and thirds
// do not add up in any float, and a trackpad sends such parts, its
// points over a cell's height: up by them and down again is a hair off
// where it began. So whatever is asked of one is asked to within a
// hair (`NEAR_A_ROW`), and no view is left a hair off a row, which
// nobody could see and which would still be a view between two.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct RowsDown(f64);

impl RowsDown {
    pub const NONE: Self = Self(0.0);

    #[must_use]
    pub const fn of_rows(rows: usize) -> Self {
        Self::of_each(rows, RowsTall::ROW)
    }

    // The foot of so many things one under another, each as tall.
    #[must_use]
    pub const fn of_each(count: usize, tall: RowsTall) -> Self {
        Self(f64_from_usize(count) * f64_from_f32(tall.0))
    }

    #[must_use]
    pub const fn get(self) -> f32 {
        f32_from_f64(self.0)
    }

    #[must_use]
    pub const fn and(self, more: Self) -> Self {
        Self(self.0 + more.0)
    }

    #[must_use]
    pub const fn less(self, by: Self) -> Self {
        Self(self.0 - by.0)
    }

    #[must_use]
    pub fn is_above(self, other: Self) -> bool {
        other.0 - self.0 > f64::from(NEAR_A_ROW)
    }

    // Of things one under another from none down, each as tall, the
    // one this is in, and how much of that one is above this. Things
    // with no height have none that anything is in.
    #[must_use]
    pub fn among(self, each: RowsTall) -> (usize, Self) {
        if each.is_none() || self <= Self::NONE {
            return (0, Self::NONE);
        }
        let tall = f64::from(each.0);
        let at = floor_usize(self.0 / tall);
        let into = self.less(Self::of_each(at, each));
        if !into.is_above(Self(tall)) {
            return (at.saturating_add(1), Self::NONE);
        }
        if Self::NONE.is_above(into) {
            (at, into)
        } else {
            (at, Self::NONE)
        }
    }

    // How many rows one under another, the first with its top here,
    // have their tops above `foot`.
    #[must_use]
    pub fn rows_above(self, foot: Self) -> usize {
        ceil_usize(foot.0 - self.0 - f64::from(NEAR_A_ROW))
    }
}

impl From<RowPart> for RowsDown {
    fn from(part: RowPart) -> Self {
        Self(part.0.into())
    }
}

impl From<RowsUp> for RowsDown {
    fn from(up: RowsUp) -> Self {
        Self(-f64::from(up.0))
    }
}

impl From<RowsTall> for RowsDown {
    fn from(tall: RowsTall) -> Self {
        Self(tall.0.into())
    }
}
