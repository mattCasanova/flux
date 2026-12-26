use std::time::Instant;

use super::reveal::{End, Reveal};
use crate::constants::RAIL_WIDTH;

// What the sidebar is. As a rail it is only as wide as its icons,
// and opens to its full width over the panes while it is pointed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarForm {
    // It comes back as what it was.
    Hidden { as_rail: bool },
    Rail,
    Full,
}

// The same, as the sidebar holds it: only a rail is open so far, and
// one that is shown again comes back closed. What turns on which it
// is, is said here. Each `full` is the full panel's width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Form {
    Hidden { as_rail: bool },
    Rail(Reveal),
    Full,
}

impl Form {
    const CLOSED_RAIL: Self = Self::Rail(Reveal::Resting(End::Closed));

    pub(super) const fn of(form: SidebarForm) -> Self {
        match form {
            SidebarForm::Hidden { as_rail } => Self::Hidden { as_rail },
            SidebarForm::Rail => Self::CLOSED_RAIL,
            SidebarForm::Full => Self::Full,
        }
    }

    // Which of the three it is, however far a rail is open.
    pub(super) const fn named(self) -> SidebarForm {
        match self {
            Self::Hidden { as_rail } => SidebarForm::Hidden { as_rail },
            Self::Rail(_) => SidebarForm::Rail,
            Self::Full => SidebarForm::Full,
        }
    }

    pub(super) const fn shown(self) -> bool {
        !matches!(self, Self::Hidden { .. })
    }

    // Hidden, or shown again as it was.
    pub(super) const fn toggled(self) -> Self {
        match self {
            Self::Hidden { as_rail: true } => Self::CLOSED_RAIL,
            Self::Hidden { as_rail: false } => Self::Full,
            Self::Rail(_) => Self::Hidden { as_rail: true },
            Self::Full => Self::Hidden { as_rail: false },
        }
    }

    // The old Flux's: from hidden it shows, as a rail, whatever it
    // was before.
    pub(super) const fn rail_toggled(self) -> Self {
        match self {
            Self::Rail(_) => Self::Full,
            Self::Full | Self::Hidden { .. } => Self::CLOSED_RAIL,
        }
    }

    pub(super) const fn room(self, full: f32) -> f32 {
        match self {
            Self::Hidden { .. } => 0.0,
            Self::Rail(_) => RAIL_WIDTH,
            Self::Full => full,
        }
    }

    pub(super) fn drawn_width(self, full: f32, now: Instant) -> f32 {
        match self {
            Self::Rail(reveal) => {
                (open_rail(full) - RAIL_WIDTH).mul_add(reveal.at(now), RAIL_WIDTH)
            }
            Self::Hidden { .. } | Self::Full => self.room(full),
        }
    }

    pub(super) fn reach(self, full: f32, now: Instant) -> f32 {
        match self {
            Self::Rail(reveal) if reveal.heading() == End::Open => open_rail(full),
            Self::Hidden { .. } | Self::Rail(_) | Self::Full => self.drawn_width(full, now),
        }
    }

    // How much of its words shows.
    pub(super) fn words(self, now: Instant) -> f32 {
        match self {
            Self::Rail(reveal) => reveal.at(now),
            Self::Hidden { .. } | Self::Full => 1.0,
        }
    }

    pub(super) fn aim(&mut self, to: End, animate: bool, now: Instant) -> bool {
        match self {
            Self::Rail(reveal) => reveal.aim(to, animate, now),
            Self::Hidden { .. } | Self::Full => false,
        }
    }

    pub(super) fn tick(&mut self, now: Instant) -> bool {
        match self {
            Self::Rail(reveal) => reveal.tick(now),
            Self::Hidden { .. } | Self::Full => false,
        }
    }

    pub(super) const fn next_frame(self) -> Option<Instant> {
        match self {
            Self::Rail(reveal) => reveal.next_frame(),
            Self::Hidden { .. } | Self::Full => None,
        }
    }
}

// Never narrower open than closed, whatever width it is handed.
const fn open_rail(full: f32) -> f32 {
    full.max(RAIL_WIDTH)
}
