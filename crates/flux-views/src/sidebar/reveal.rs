use std::time::Instant;

use crate::constants::{RAIL_FRAME, RAIL_TRAVEL};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum End {
    Closed,
    Open,
}

impl End {
    const fn share(self) -> f32 {
        match self {
            Self::Closed => 0.0,
            Self::Open => 1.0,
        }
    }
}

// How far a rail is open over the panes, from 0, as wide as its
// icons, to 1, as wide as the full panel: the old Flux's, handed
// every moment. At rest it holds none, so it is one value however
// long it has rested.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Reveal {
    Resting(End),
    Moving {
        from: f32,
        to: End,
        since: Instant,
        // When its next frame is to be drawn.
        due: Instant,
    },
}

impl Reveal {
    // From wherever it is, or there at once where nothing is to
    // move. True when it was not already on its way there.
    pub(super) fn aim(&mut self, to: End, animate: bool, now: Instant) -> bool {
        if self.heading() == to {
            return false;
        }
        *self = if animate {
            Self::Moving {
                from: self.at(now),
                to,
                since: now,
                due: next_after(now, now),
            }
        } else {
            Self::Resting(to)
        };
        true
    }

    pub(super) const fn heading(self) -> End {
        match self {
            Self::Resting(end) | Self::Moving { to: end, .. } => end,
        }
    }

    // It sets off fast and settles gently.
    pub(super) fn at(self, now: Instant) -> f32 {
        match self {
            Self::Resting(end) => end.share(),
            Self::Moving {
                from, to, since, ..
            } => {
                let gone = now.saturating_duration_since(since).as_secs_f32();
                let left = 1.0 - (gone / RAIL_TRAVEL.as_secs_f32()).min(1.0);
                let eased = left.powi(3).mul_add(-1.0, 1.0);
                (to.share() - from).mul_add(eased, from)
            }
        }
    }

    // True when a frame is due, and not between two, however often
    // it is asked: it keeps its own pace, and not that of whoever
    // asks. The last is due when it arrives, and draws where it
    // rests.
    pub(super) fn tick(&mut self, now: Instant) -> bool {
        let Self::Moving { to, since, due, .. } = self else {
            return false;
        };
        if now < *due {
            return false;
        }
        if now >= *since + RAIL_TRAVEL {
            *self = Self::Resting(*to);
        } else {
            *due = next_after(now, *since);
        }
        true
    }

    // None at rest: nothing is to wake for it.
    pub(super) const fn next_frame(self) -> Option<Instant> {
        match self {
            Self::Resting(_) => None,
            Self::Moving { due, .. } => Some(due),
        }
    }
}

// The frame after one drawn at `now`, and no later than it arrives.
fn next_after(now: Instant, since: Instant) -> Instant {
    (now + RAIL_FRAME).min(since + RAIL_TRAVEL)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{End, Reveal};
    use crate::constants::{RAIL_FRAME, RAIL_TRAVEL};

    const CLOSED: Reveal = Reveal::Resting(End::Closed);
    const OPEN: Reveal = Reveal::Resting(End::Open);

    fn setting_off(t0: Instant) -> Reveal {
        let mut reveal = CLOSED;
        assert!(reveal.aim(End::Open, true, t0));
        reveal
    }

    #[test]
    fn it_takes_the_old_flux_s_time_and_is_most_of_the_way_at_half_of_it() {
        assert_eq!(RAIL_TRAVEL, Duration::from_millis(170));
        let t0 = Instant::now();
        let reveal = setting_off(t0);
        assert_eq!(reveal.at(t0), 0.0);
        let half = reveal.at(t0 + RAIL_TRAVEL / 2);
        assert!((half - 0.875).abs() < 1e-5, "1 less a half cubed: {half}");
        assert_eq!(reveal.at(t0 + RAIL_TRAVEL), 1.0);
        assert_eq!(reveal.at(t0 + RAIL_TRAVEL * 10), 1.0);
    }

    #[test]
    fn turned_round_half_way_it_goes_back_from_where_it_is() {
        let t0 = Instant::now();
        let mut reveal = setting_off(t0);
        let turned = t0 + RAIL_TRAVEL / 2;
        let there = reveal.at(turned);
        assert!(reveal.aim(End::Closed, true, turned));
        assert_eq!(reveal.at(turned), there, "no jump");
        let back = reveal.at(turned + RAIL_TRAVEL / 2);
        assert!((back - there / 8.0).abs() < 1e-5, "{back}");
        assert_eq!(reveal.at(turned + RAIL_TRAVEL), 0.0);
    }

    #[test]
    fn sent_where_it_is_already_going_it_does_not_start_again() {
        let t0 = Instant::now();
        let mut reveal = setting_off(t0);
        let before = reveal;
        assert!(!reveal.aim(End::Open, true, t0 + RAIL_TRAVEL / 2));
        assert_eq!(reveal, before);
        let mut open = OPEN;
        assert!(!open.aim(End::Open, true, t0));
        assert_eq!(open, OPEN);
    }

    #[test]
    fn with_nothing_to_move_it_is_there_at_once() {
        let t0 = Instant::now();
        let mut reveal = CLOSED;
        assert!(reveal.aim(End::Open, false, t0));
        assert_eq!(reveal, OPEN);
        assert!(reveal.aim(End::Closed, false, t0));
        assert_eq!(reveal, CLOSED);
    }

    #[test]
    fn a_frame_is_due_every_16_ms_and_the_last_when_it_arrives() {
        let t0 = Instant::now();
        let mut reveal = setting_off(t0);
        let first = t0 + RAIL_FRAME;
        assert_eq!(reveal.next_frame(), Some(first));
        assert!(!reveal.tick(t0 + Duration::from_millis(15)), "not yet");
        assert!(reveal.tick(first));
        assert!(!reveal.tick(first), "drawn once");
        assert_eq!(reveal.next_frame(), Some(first + RAIL_FRAME));
        let late = t0 + Duration::from_millis(167);
        assert!(reveal.tick(late));
        let arrived = t0 + RAIL_TRAVEL;
        assert_eq!(reveal.next_frame(), Some(arrived));
        assert!(reveal.tick(arrived), "where it rests is drawn");
        assert_eq!(reveal, OPEN);
        assert!(!reveal.tick(arrived));
        assert_eq!(reveal.next_frame(), None);
    }
}
