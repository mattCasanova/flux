use flux_keys::MouseDid;
use flux_math::Point;
use flux_mux::PaneId;
use flux_views::{Hit, OutputSpot};

use super::{State, scene};
use crate::contents::mouse;
use crate::handed::Handed;

// The pane whose program was sent a press, until the button is let go:
// the drag and the release are that program's, wherever the pointer goes.
#[derive(Debug, Default)]
pub(super) struct Reports {
    held: Option<PaneId>,
}

impl Reports {
    pub(super) const fn holds(&self) -> bool {
        self.held.is_some()
    }
}

// A left press on a pane: whether it is its program's, and whether what
// is drawn changed. One that is not selects. Shift is the way past a
// program that asked for the mouse, as in xterm, and is asked about at
// the press alone.
pub(super) fn press(state: &mut State, pane: PaneId, handed: Handed<'_>) -> (bool, bool) {
    if state.modifiers.shift {
        return (false, false);
    }
    let told = tell(state, pane, MouseDid::Pressed, handed).unwrap_or_default();
    if told.0 {
        state.reports.held = Some(pane);
    }
    told
}

// The pointer moved with the button held since a press that was a
// program's.
pub(super) fn drag(state: &mut State, handed: Handed<'_>) -> bool {
    let Some(pane) = state.reports.held else {
        return false;
    };
    tell(state, pane, MouseDid::Dragged, handed).is_some_and(|(_, changed)| changed)
}

// The release goes where its press went.
pub(super) fn let_go(state: &mut State, handed: Handed<'_>) -> bool {
    let Some(pane) = state.reports.held.take() else {
        return false;
    };
    tell(state, pane, MouseDid::Released, handed).is_some_and(|(_, changed)| changed)
}

// The pointer moved with nothing held: a program it is over may have
// asked to be told of every move. Not with Shift held, as for a press.
pub(super) fn moved(state: &mut State, handed: Handed<'_>) -> bool {
    let over = state.pointer.and_then(|at| scene::hit(state, handed, at));
    let Some(Hit::Pane(pane)) = over.filter(|_| !state.modifiers.shift) else {
        return false;
    };
    tell(state, pane, MouseDid::Moved, handed).is_some_and(|(_, changed)| changed)
}

// None where the pointer is nowhere, or the pane shows no rows: but a
// release, which is then told where the program last heard the mouse was.
fn tell(
    state: &mut State,
    pane: PaneId,
    did: MouseDid,
    handed: Handed<'_>,
) -> Option<(bool, bool)> {
    let at: Option<Point> = state.pointer;
    let spot = at.and_then(|at| scene::output_spot(state, handed, (pane, at)));
    let on = spot.map(OutputSpot::on);
    if on.is_none() && did != MouseDid::Released {
        return None;
    }
    Some(mouse::tell(&mut state.contents, pane, did, on))
}
