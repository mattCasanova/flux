use std::mem;

use flux_input::{Key, Modifiers, NamedKey, Press};
use flux_paneframe::{Beside, BlockId, BlockPart, By, NoClear, PaneFrame, Picking};
use flux_views::BoxPaste;

use super::{PaneShell, typed};
use crate::typing::{NewInPane, Outcome, Typed, Typing};

// The block a person has picked out of a pane's, and what is done with it:
// the old Flux's rules (`state/block_nav.rs`, `app/rerun.rs`). Which block
// is picked is the shell's to hold, as it knows when the block has gone;
// the pane keeps what the last frame said of it.

// A step may move the view, as the wheel does: a key typed after puts it
// back at rest.
pub(crate) fn pick(pane: &mut PaneShell, what: Picking) -> Option<PaneFrame> {
    if what == Picking::Nothing && pane.picked.is_none() {
        return None;
    }
    pane.wheel_turned |= matches!(what, Picking::Beside(_));
    pane.shell.pick(what);
    pane.take()
}

// The block a key acts on where it names none: the one picked, and with
// none picked the newest whose command has ended.
pub(crate) fn to_act_on(pane: &PaneShell) -> Option<BlockId> {
    pane.picked.or_else(|| pane.shell.last_ended_block())
}

// With a block picked and nothing in the box, the arrows step from block to
// block: there is no line for them to move in, and the history is a step
// down past the newest block away. None of any other key.
pub(super) fn arrow(pane: &mut PaneShell, typing: Typing<'_>) -> Option<Typed<NewInPane>> {
    let Typing::Key { key, held, .. } = typing else {
        return None;
    };
    let is_free = pane.picked.is_some() && pane.pane_box.text().is_empty();
    if !is_free || key.press != Press::Pressed || held != Modifiers::default() {
        return None;
    }
    let way = match key.logical {
        Key::Named(NamedKey::ArrowUp) => Beside::Above,
        Key::Named(NamedKey::ArrowDown) => Beside::Below,
        _ => return None,
    };
    Some(Typed {
        new: NewInPane {
            frame: pick(pane, Picking::Beside(way)),
            in_the_box: false,
        },
        outcome: Outcome::Taken,
    })
}

// Why a block's line was not put back in the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoRerun {
    NoBlock,
    CommandRuns,
    NoBox,
    Gone,
    // Its shell said no line for it.
    NotKept,
    TooLong,
}

// A block's line goes back in the box in place of what is there, as one
// edit that one undo takes back, and the view goes to the box. It is not
// run: Enter does that. A block picked stays picked.
pub(crate) fn run_again(
    pane: &mut PaneShell,
    block: Option<BlockId>,
) -> Result<NewInPane, NoRerun> {
    let block = block.or_else(|| to_act_on(pane)).ok_or(NoRerun::NoBlock)?;
    if !pane.pane_box.has_keys() {
        let runs = pane.told.run_time.since().is_some();
        return Err(if runs {
            NoRerun::CommandRuns
        } else {
            NoRerun::NoBox
        });
    }
    let line = pane.shell.block_text(block, BlockPart::Command);
    let line = line.ok_or(NoRerun::Gone)?.text;
    if line.is_empty() {
        return Err(NoRerun::NotKept);
    }
    let all = pane.pane_box.text().len();
    let _selected = pane.pane_box.select(0, all, By::Character);
    if pane.pane_box.paste(&line) == BoxPaste::TooLong {
        let _shown = pane.pane_box.deselect();
        return Err(NoRerun::TooLong);
    }
    if mem::take(&mut pane.wheel_turned) {
        pane.shell.rest();
    }
    let new = typed::completed(pane, true);
    let frame = pane.take().or(new.frame);
    Ok(NewInPane { frame, ..new })
}

// The pane is cleared down to its shell's prompt, the old Flux's Cmd+K:
// its blocks go, and the one picked with them. What is typed in the box
// stays, its undo too.
pub(crate) fn clear(pane: &mut PaneShell) -> Result<Option<PaneFrame>, NoClear> {
    pane.shell.clear()?;
    pane.wheel_turned = false;
    Ok(pane.take())
}
