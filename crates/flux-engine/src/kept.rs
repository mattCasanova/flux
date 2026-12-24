use flux_math::TerminalSize;
use flux_mux::PaneId;

use crate::shell::NoShell;

// What one `keep` came to. A pane it could not fill is handed back
// with why, and so is each pane whose shell has ended: the mux is
// not `keep`'s to change.
//
// Whoever is handed either list owes two things, and then a keep
// again. A pane that could not be filled is closed, or has the
// reason said in it (`say_in`), which fills it. A pane whose shell
// has ended is closed: nothing else takes the end back. Until both
// are done no shell is told its size or whether it is on screen, as
// a keep that knows of such a pane tells nothing.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    // Whether what a pane on screen shows changed.
    pub(crate) changed: bool,
    pub(crate) unfilled: Vec<Unfilled>,
    // In the mux's order, so that closing them goes the same way at
    // every run.
    pub(crate) ended: Vec<PaneId>,
}

// What came of closing the panes a keep handed back for their
// shells' ends and keeping again: whether to go round once more.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Round {
    // Nothing is handed back.
    Settled,
    // Something is handed back that another round would not mend,
    // and it is said in the log: no round follows.
    Stuck,
    // Every pane that was closed is gone, and these have said since
    // that their shells ended too: they are to be closed, and the
    // panes kept again.
    More(Vec<PaneId>),
}

impl Kept {
    // `closed` is the panes that were closed before this keep. It
    // is `More` only where each of them is gone, so a round that
    // follows has fewer panes than the last, and the rounds end
    // whatever the mux did with a pane it was told to close.
    //
    // A pane handed back with nothing in it stops the rounds too:
    // each keep starts a process for such a pane, on the thread that
    // draws, and it was acted on once already. The panes whose
    // shells ended that are handed back with it stay open then, and
    // are handed back by the first keep of the next change.
    pub(crate) fn after_closing(self, closed: &[PaneId]) -> Round {
        let (open_yet, new): (Vec<PaneId>, Vec<PaneId>) = self
            .ended
            .into_iter()
            .partition(|pane| closed.contains(pane));
        for still in &self.unfilled {
            log::error!(
                "{:?} has no shell and was not closed for it: it is drawn empty",
                still.pane
            );
        }
        if !open_yet.is_empty() {
            log::error!("{open_yet:?} were closed, their shells having ended, and are open yet");
        }
        if self.unfilled.is_empty() && open_yet.is_empty() {
            return if new.is_empty() {
                Round::Settled
            } else {
                Round::More(new)
            };
        }
        if !new.is_empty() {
            log::error!(
                "{new:?} stay open until the next change, though their shells have ended: the panes are kept no more in this one"
            );
        }
        Round::Stuck
    }
}

#[derive(Debug)]
pub(crate) struct Unfilled {
    pub(crate) pane: PaneId,
    pub(crate) size: TerminalSize,
    pub(crate) why: NoShell,
}

#[cfg(test)]
mod tests {
    use flux_math::{Rect, Size};
    use flux_mux::{Axis, Mux, PaneId, Tab};
    use flux_testlog::logged;
    use flux_testscene::TERMINAL_SIZE;
    use log::Level;

    use super::{Kept, Round, Unfilled};
    use crate::shell::NoShell;

    const ROOM: Rect = Rect::new(230.0, 34.0, 770.0, 566.0);

    // Three panes of one mux, as only a mux makes a pane's id.
    fn three_panes() -> [PaneId; 3] {
        let mut mux = Mux::new(None);
        for axis in [Axis::Across, Axis::Down] {
            let _new = mux
                .split(axis, ROOM, Size::new(0.0, 0.0))
                .unwrap_or_else(|error| panic!("{error}"));
        }
        let panes: Vec<PaneId> = mux.tabs().iter().flat_map(Tab::pane_ids).collect();
        [panes[0], panes[1], panes[2]]
    }

    fn handed_back(unfilled: &[PaneId], ended: &[PaneId]) -> Kept {
        let unfilled = unfilled
            .iter()
            .map(|pane| Unfilled {
                pane: *pane,
                size: TERMINAL_SIZE,
                why: NoShell::new("no PTY is left"),
            })
            .collect();
        Kept {
            changed: false,
            unfilled,
            ended: ended.to_vec(),
        }
    }

    #[test]
    fn a_keep_that_hands_nothing_back_after_a_closing_is_settled_and_says_nothing() {
        let [a, b, _] = three_panes();
        let (round, lines) = logged(|| handed_back(&[], &[]).after_closing(&[a, b]));
        assert_eq!(round, Round::Settled);
        assert_eq!(lines, []);
    }

    #[test]
    fn panes_that_say_their_shells_ended_once_the_closed_are_gone_are_one_round_more() {
        let [a, b, c] = three_panes();
        let (round, lines) = logged(|| handed_back(&[], &[b, c]).after_closing(&[a]));
        assert_eq!(round, Round::More(vec![b, c]));
        assert_eq!(lines, []);
        let after_none = handed_back(&[], &[a]).after_closing(&[]);
        assert_eq!(after_none, Round::More(vec![a]), "none was closed before");
    }

    fn stay_open(panes: &[PaneId]) -> String {
        format!(
            "{panes:?} stay open until the next change, though their shells have ended: the panes are kept no more in this one"
        )
    }

    fn not_closed(pane: PaneId) -> String {
        format!("{pane:?} has no shell and was not closed for it: it is drawn empty")
    }

    // The mux closes any pane it holds, so nothing but made-up
    // values gets here: a pane closed and handed back again would
    // go round for ever.
    #[test]
    fn a_pane_that_was_closed_and_is_handed_back_again_stops_the_rounds_and_is_an_error() {
        let [a, b, c] = three_panes();
        let (round, lines) = logged(|| handed_back(&[], &[a, b, c]).after_closing(&[a, b]));
        assert_eq!(round, Round::Stuck);
        assert_eq!(
            lines,
            [
                (
                    Level::Error,
                    format!(
                        "{:?} were closed, their shells having ended, and are open yet",
                        [a, b]
                    )
                ),
                (Level::Error, stay_open(&[c]))
            ]
        );
    }

    // A pane with no shell is closed, or filled with the reason,
    // after the first keep: none is handed back by a later one.
    #[test]
    fn a_pane_handed_back_with_nothing_in_it_stops_the_rounds_and_is_an_error() {
        let [a, b, _] = three_panes();
        let (round, lines) = logged(|| handed_back(&[b], &[]).after_closing(&[a]));
        assert_eq!(round, Round::Stuck);
        assert_eq!(lines, [(Level::Error, not_closed(b))]);
    }

    #[test]
    fn panes_whose_shells_ended_stay_open_and_are_said_where_one_with_nothing_stops_the_rounds() {
        let [a, b, c] = three_panes();
        let (round, lines) = logged(|| handed_back(&[a, b], &[c]).after_closing(&[]));
        assert_eq!(round, Round::Stuck);
        assert_eq!(
            lines,
            [
                (Level::Error, not_closed(a)),
                (Level::Error, not_closed(b)),
                (Level::Error, stay_open(&[c]))
            ]
        );
    }
}
