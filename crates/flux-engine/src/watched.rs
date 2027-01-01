use flux_paneframe::{Facts, ProgramSays};
use flux_views::Dot;

// What ended in a pane while nobody was looking, which is while its tab
// was not in front or another pane of its tab had the whole room, and whether its bell rang then or a program put up a
// notice, which is marked as a bell is: the old Flux's rule. Whatever ends in the tab in front
// is seen as it does, in the pane in focus or in one beside it, and is not
// news once the tab goes behind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Watched {
    // A shell is on screen from its making.
    #[default]
    InFront,
    // The worst of what ended since: a command that then went well does
    // not hide one that failed. One whose end was missed has finished.
    Behind(Option<Dot>),
}

impl Watched {
    // In front again, all of it is seen.
    pub(crate) const fn show(&mut self, shown: bool) {
        *self = match *self {
            _ if shown => Self::InFront,
            Self::InFront => Self::Behind(None),
            Self::Behind(worst) => Self::Behind(worst),
        };
    }

    // From one take to the next. More than one may have ended between the
    // two: the last that failed is told apart from the last that ended, so
    // a failure is never lost to what ended after it.
    pub(crate) fn learn(&mut self, was: &Facts, now: &Facts) {
        let Self::Behind(worst) = self else {
            return;
        };
        if now.last_ended.is_some() && now.last_ended != was.last_ended {
            *worst = (*worst).max(Some(Dot::Finished));
        }
        if now.last_failed.is_some() && now.last_failed != was.last_failed {
            *worst = (*worst).max(Some(Dot::Failed));
        }
        // A program that says it is done with its work, or has stopped on
        // a failure, is noted as a command that ended so: an agent done
        // with a turn. Only one that was busy, so one that says "done"
        // twice is noted once.
        let was_busy = matches!(was.says, Some(ProgramSays::Working | ProgramSays::Blocked));
        let rested = match now.says.filter(|_| was_busy) {
            Some(ProgramSays::Done) => Some(Dot::Finished),
            Some(ProgramSays::Error) => Some(Dot::Failed),
            Some(ProgramSays::Idle | ProgramSays::Working | ProgramSays::Blocked) | None => None,
        };
        let called = now.rang != was.rang || now.noticed != was.noticed;
        *worst = (*worst).max(rested).max(called.then_some(Dot::Bell));
    }

    pub(crate) const fn unseen(self) -> Option<Dot> {
        match self {
            Self::InFront => None,
            Self::Behind(worst) => worst,
        }
    }
}

#[cfg(test)]
mod tests {
    use flux_blocks::{CommandLine, End, Scrollback};
    use flux_paneframe::Facts;
    use flux_views::Dot;

    use super::Watched;

    const fn with(exit_code: i32) -> End {
        End::Known {
            exit_code,
            ran_for: None,
        }
    }

    // A pane's shell, and what was last taken of it.
    struct Taken {
        kept: Scrollback,
        facts: Facts,
        watched: Watched,
    }

    impl Taken {
        fn new() -> Self {
            Self {
                kept: Scrollback::new(1),
                facts: Facts::NONE,
                watched: Watched::default(),
            }
        }

        // One take, after commands that ended so.
        fn after<const N: usize>(&mut self, ends: [End; N]) -> Option<Dot> {
            for how in ends {
                self.kept.start(&[], CommandLine::NotKnown, None);
                self.kept.end(&[], how);
            }
            let now = Facts {
                last_ended: self.kept.last_ended(),
                last_failed: self.kept.last_failed(),
                ..Facts::NONE
            };
            self.watched.learn(&self.facts, &now);
            self.facts = now;
            self.watched.unseen()
        }

        fn behind() -> Self {
            let mut taken = Self::new();
            taken.watched.show(false);
            taken
        }
    }

    #[test]
    fn behind_the_worst_that_ended_stands_whatever_the_order_in_one_take_or_in_two() {
        let well = Some(Dot::Finished);
        let failed = Some(Dot::Failed);
        for (first, second, dot) in [
            (with(0), with(0), well),
            (End::NotKnown, with(0), well),
            (with(130), with(0), failed),
            (with(1), End::NotKnown, failed),
            (with(0), with(1), failed),
            (with(1), with(1), failed),
        ] {
            assert_eq!(Taken::behind().after([first, second]), dot);
            let mut in_two = Taken::behind();
            let _first = in_two.after([first]);
            assert_eq!(in_two.after([second]), dot, "{first:?} then {second:?}");
        }
        assert_eq!(Taken::behind().after([]), None);
    }

    #[test]
    fn in_front_nothing_is_unseen_and_nothing_comes_back_once_behind() {
        let mut taken = Taken::new();
        assert_eq!(taken.after([with(1), with(0)]), None);
        taken.watched.show(false);
        assert_eq!(taken.after([]), None, "it was seen");
        assert_eq!(
            taken.after([with(0)]),
            Some(Dot::Finished),
            "not the failure"
        );
        assert_eq!(taken.after([with(1)]), Some(Dot::Failed));
        taken.watched.show(false);
        assert_eq!(taken.after([]), Some(Dot::Failed), "behind still");
        taken.watched.show(true);
        assert_eq!(taken.after([]), None);
        taken.watched.show(false);
        assert_eq!(taken.after([]), None);
    }
}
