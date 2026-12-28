use std::time::Instant;

use flux_math::{Point, RowsUp};
use flux_mux::PaneId;
use flux_paneframe::{By, Selecting, Spot};
use flux_views::{OutputSpot, PaneSpot};

use super::{State, block_keys, block_menu, scene};
use crate::constants::{
    A_RUN_OF_PRESSES, FASTEST_DRAG_SCROLL, SCROLL_WHILE_DRAGGED, SPREAD_OF_A_RUN,
};
use crate::contents::selected;
use crate::handed::Handed;

// What the pointer does in a pane, but for the menu over it: a press begins a
// selection in what is there, its output or its box, two at one spot one by
// words and three one by lines, and a drag takes it further. What is selected
// is the pane's to keep. The old Flux's rules.
#[derive(Debug, Default)]
pub(super) struct Selects {
    last: Option<Pressed>,
    drag: Option<Drag>,
}

#[derive(Clone, Copy, Debug)]
struct Pressed {
    now: Instant,
    at: Point,
    pane: PaneId,
    in_the_box: bool,
    by: By,
}

// The button is held since such a press.
#[derive(Clone, Copy, Debug)]
struct Drag {
    pane: PaneId,
    by: By,
    began: Began,
}

#[derive(Clone, Copy, Debug)]
enum Began {
    InTheOutput(Option<Scrolls>),
    // At this byte of its text.
    InTheBox(usize),
}

// The pointer is over the pane's top, or under the foot of its rows: the view
// goes on that way while it stays there, and the selection with it.
#[derive(Clone, Copy, Debug)]
struct Scrolls {
    by: RowsUp,
    to: Spot,
    next: Instant,
}

impl Selects {
    pub(super) const fn drags(&self) -> bool {
        self.drag.is_some()
    }

    pub(super) const fn let_go(&mut self) {
        self.drag = None;
    }

    pub(super) fn next_scroll(&self) -> Option<Instant> {
        match self.drag?.began {
            Began::InTheOutput(scrolls) => scrolls.map(|scrolls| scrolls.next),
            Began::InTheBox(_) => None,
        }
    }

    // A press soon after one at the same spot of the same thing is one of a
    // run, and a fourth begins another.
    fn count(&mut self, now: Pressed) -> By {
        let is_one_more = self.last.is_some_and(|last| {
            let near = |one: f32, other: f32| (one - other).abs() < SPREAD_OF_A_RUN;
            now.now.saturating_duration_since(last.now) < A_RUN_OF_PRESSES
                && near(now.at.x, last.at.x)
                && near(now.at.y, last.at.y)
                && (now.pane, now.in_the_box) == (last.pane, last.in_the_box)
        });
        let by = match self.last.filter(|_| is_one_more).map(|last| last.by) {
            None | Some(By::Line) => By::Character,
            Some(By::Character) => By::Word,
            Some(By::Word) => By::Line,
        };
        self.last = Some(Pressed { by, ..now });
        by
    }
}

// True when what is drawn changed. One with Shift takes what is selected
// further, and any other ends it.
pub(super) fn press(state: &mut State, pane: PaneId, handed: Handed<'_>) -> bool {
    let Some(at) = state.pointer else {
        return false;
    };
    let Some(spot) = scene::spot(state, handed, (pane, at)) else {
        return false;
    };
    let by = state.selects.count(Pressed {
        now: handed.now,
        at,
        pane,
        in_the_box: matches!(spot, PaneSpot::Box(_)),
        by: By::Character,
    });
    let extends = state.modifiers.shift && by == By::Character;
    let contents = &mut state.contents;
    let (began, changed) = match spot {
        PaneSpot::Output(spot) => {
            let left_the_box = selected::deselect_the_box(contents, pane);
            let begins = spot_by(spot, by);
            let what = if extends && selected::has_begun(contents, pane) {
                Selecting::GoesTo(begins)
            } else {
                Selecting::Begins { at: begins, by }
            };
            let selected = selected::select(contents, pane, what);
            (Began::InTheOutput(None), selected || left_the_box)
        }
        PaneSpot::Box(byte) => {
            let left_the_output = selected::select(contents, pane, Selecting::Ends);
            let from = selected::began_in_the_box(contents, pane).filter(|_| extends);
            let from = from.unwrap_or(byte);
            let selected = selected::select_in_the_box(contents, pane, (from, byte, by));
            (Began::InTheBox(from), selected || left_the_output)
        }
    };
    state.selects.drag = Some(Drag { pane, by, began });
    changed
}

// The button is let go. A press on the output that selected nothing was a
// click: it picks the block it was on, and lets the pick go where it was on
// none, as in the old Flux. True when what is drawn changed.
pub(super) fn let_go(state: &mut State, handed: Handed<'_>) -> bool {
    let Some(drag) = state.selects.drag.take() else {
        return false;
    };
    let is_a_click = matches!(drag.began, Began::InTheOutput(_))
        && drag.by == By::Character
        && selected::text(&state.contents, drag.pane).is_none();
    if !is_a_click {
        return false;
    }
    let under = block_menu::under_the_pointer(state, handed);
    let on = under.filter(|(pane, _)| *pane == drag.pane);
    block_keys::press(state, drag.pane, on.map(|(_, spot)| spot.block))
}

const fn spot_by(spot: OutputSpot, by: By) -> Spot {
    match by {
        By::Character => spot.between(),
        By::Word | By::Line => spot.on(),
    }
}

// A drag whose pane is there no more is over.
pub(super) fn drag(state: &mut State, at: Point, handed: Handed<'_>) -> bool {
    let Some(drag) = state.selects.drag else {
        return false;
    };
    let on = (drag.pane, at);
    match drag.began {
        Began::InTheBox(from) => {
            let Some(byte) = scene::box_byte(state, handed, on) else {
                state.selects.let_go();
                return false;
            };
            selected::select_in_the_box(&mut state.contents, drag.pane, (from, byte, drag.by))
        }
        Began::InTheOutput(was) => {
            let Some(spot) = scene::output_spot(state, handed, on) else {
                state.selects.let_go();
                return false;
            };
            let to = spot_by(spot, drag.by);
            let scrolls = (spot.over().abs() > 0.0).then(|| Scrolls {
                by: RowsUp::new(rows_a_scroll(spot.over())),
                to,
                next: was.map_or(handed.now, |was| was.next),
            });
            state.selects.drag = Some(Drag {
                began: Began::InTheOutput(scrolls),
                ..drag
            });
            selected::select(&mut state.contents, drag.pane, Selecting::GoesTo(to))
        }
    }
}

// The further past the edge, the faster, up to a most.
const fn rows_a_scroll(over: f32) -> f32 {
    let rows = over.abs().ceil().min(FASTEST_DRAG_SCROLL);
    rows.copysign(over)
}

// The clock's part of a drag past an edge. True when what is drawn changed.
pub(super) fn tick(state: &mut State, now: Instant) -> bool {
    let Some(Drag {
        pane,
        by,
        began: Began::InTheOutput(Some(scrolls)),
    }) = state.selects.drag
    else {
        return false;
    };
    if now < scrolls.next {
        return false;
    }
    let next = Scrolls {
        next: now + SCROLL_WHILE_DRAGGED,
        ..scrolls
    };
    state.selects.drag = Some(Drag {
        pane,
        by,
        began: Began::InTheOutput(Some(next)),
    });
    selected::scroll_to(&mut state.contents, pane, scrolls.by, scrolls.to)
}
