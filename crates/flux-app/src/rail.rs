//! The sidebar as a rail: how far it is open over the panes.
//!
//! As a rail the sidebar is only as wide as its icons. When the
//! pointer comes onto it, it opens to its full width over the panes
//! (which do not move), and closes again when the pointer leaves.
//! This file is the opening and closing: a number from 0 (rail) to 1
//! (open) that eases from where it is to where it is going. Plain
//! times in, a number out; the app draws with it.

use std::time::{Duration, Instant};

/// How long the rail takes to open or close.
pub(crate) const TRAVEL: Duration = Duration::from_millis(170);
/// How often it is redrawn on the way.
pub(crate) const FRAME: Duration = Duration::from_millis(16);

#[derive(Debug, Clone, Copy)]
pub(crate) struct Reveal {
    /// How far open it was when it last set off, and where to.
    from: f32,
    to: f32,
    since: Instant,
}

impl Reveal {
    /// Closed, and going nowhere.
    pub(crate) const fn closed(now: Instant) -> Self {
        Self {
            from: 0.0,
            to: 0.0,
            // With nowhere to go it is at rest whenever it began.
            since: now,
        }
    }

    /// Head for open or closed from wherever it is now. With
    /// `animate` off it is there at once. Does nothing if it is
    /// already headed there.
    #[expect(
        clippy::float_cmp,
        reason = "`to` is only ever set to exactly 0.0 or 1.0"
    )]
    pub(crate) fn aim(&mut self, open: bool, animate: bool, now: Instant) {
        let to = if open { 1.0 } else { 0.0 };
        if to == self.to {
            return;
        }
        *self = Self {
            from: if animate { self.at(now) } else { to },
            to,
            since: now,
        };
    }

    /// How far open it is at `now`: 0 is the rail, 1 is fully open.
    /// It sets off fast and settles gently.
    pub(crate) fn at(&self, now: Instant) -> f32 {
        let gone = now.saturating_duration_since(self.since).as_secs_f32() / TRAVEL.as_secs_f32();
        let t = gone.clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        self.from + (self.to - self.from) * eased
    }

    /// Still on its way at `now`.
    #[expect(
        clippy::float_cmp,
        reason = "`from` is given the very value of `to` when there is no way to go"
    )]
    pub(crate) fn moving(&self, now: Instant) -> bool {
        self.from != self.to && now.saturating_duration_since(self.since) < TRAVEL
    }

    /// Where it is headed: open or closed.
    pub(crate) fn opening(&self) -> bool {
        self.to > 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "at rest and at the end of its travel the reveal is exactly 0.0 or 1.0, and two readings at one instant are the same number"
    )]
    fn it_opens_over_its_travel_time_and_stops() {
        let t0 = Instant::now();
        let mut reveal = Reveal::closed(t0);
        assert_eq!(reveal.at(t0), 0.0);
        assert!(!reveal.moving(t0));
        reveal.aim(true, true, t0);
        assert_eq!(reveal.at(t0), 0.0, "it starts from where it was");
        assert!(reveal.moving(t0) && reveal.opening());
        let half = reveal.at(t0 + TRAVEL / 2);
        assert!(
            half > 0.5 && half < 1.0,
            "past halfway at half time: {half}"
        );
        assert_eq!(reveal.at(t0 + TRAVEL), 1.0);
        assert!(!reveal.moving(t0 + TRAVEL));
        assert_eq!(reveal.at(t0 + TRAVEL * 10), 1.0);
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "at rest and at the end of its travel the reveal is exactly 0.0 or 1.0, and two readings at one instant are the same number"
    )]
    fn turned_round_midway_it_goes_back_from_where_it_is() {
        let t0 = Instant::now();
        let mut reveal = Reveal::closed(t0);
        reveal.aim(true, true, t0);
        let mid = t0 + TRAVEL / 3;
        let there = reveal.at(mid);
        reveal.aim(false, true, mid);
        assert_eq!(reveal.at(mid), there, "no jump");
        assert!(reveal.at(mid + TRAVEL / 2) < there);
        assert_eq!(reveal.at(mid + TRAVEL), 0.0);
        // Aimed where it is already going: nothing restarts.
        let later = mid + TRAVEL / 2;
        let before = reveal.at(later);
        reveal.aim(false, true, later);
        assert_eq!(reveal.at(later), before);
    }

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "at rest and at the end of its travel the reveal is exactly 0.0 or 1.0, and two readings at one instant are the same number"
    )]
    fn without_motion_it_is_there_at_once() {
        let t0 = Instant::now();
        let mut reveal = Reveal::closed(t0);
        reveal.aim(true, false, t0);
        assert_eq!(reveal.at(t0), 1.0);
        assert!(!reveal.moving(t0));
        reveal.aim(false, false, t0);
        assert_eq!(reveal.at(t0), 0.0);
    }
}
