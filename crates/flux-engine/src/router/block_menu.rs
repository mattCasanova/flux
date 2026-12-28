use flux_math::Rect;
use flux_mux::PaneId;
use flux_paneframe::{BlockId, BlockOffers, BlockPart, Headed};
use flux_views::{BlockSpot, Hit};

use super::{State, over, pointer, scene};
use crate::constants::{
    BLOCK_COPY_BOTH, BLOCK_COPY_BRANCH, BLOCK_COPY_COMMAND, BLOCK_COPY_FOLDER, BLOCK_COPY_OUTPUT,
    BLOCK_RUN_AGAIN,
};
use crate::contents::blocks;
use crate::handed::Handed;
use crate::over::{Deed, Offer, Thing};

// The menu of a block: the old Flux's, on the menu a tab has.
//
// The block the pointer is over, and the button its header shows for that.
// None while a part holds the pointer, and under anything that lies over
// the pane.
pub(super) fn under_the_pointer(state: &State, handed: Handed<'_>) -> Option<(PaneId, BlockSpot)> {
    let at = pointer::free_pointer(state)?;
    let Some(Hit::Pane(pane)) = scene::hit(state, handed, at) else {
        return None;
    };
    let spot = scene::block_at(state, handed, (pane, at))?;
    Some((pane, spot))
}

// A left press that was not the program's. True where it was on a header's
// button, which then lets the menu down from under itself: a press there
// selects nothing, whether a menu opened or the block had nothing to offer.
pub(super) fn press(state: &mut State, pane: PaneId, handed: Handed<'_>) -> bool {
    let on = under_the_pointer(state, handed).filter(|(under, spot)| {
        // The press was on this pane.
        *under == pane && spot.is_on_the_button
    });
    let Some((_, spot)) = on else {
        return false;
    };
    let _opened = open(state, pane, spot.block, spot.button);
    true
}

// A right press anywhere on a block lets it down from where the pointer is.
pub(super) fn open_at_the_pointer(state: &mut State, pane: PaneId, handed: Handed<'_>) -> bool {
    let on = under_the_pointer(state, handed).filter(|(under, _)| *under == pane);
    let from = over::at_the_pointer(state);
    let Some(((_, spot), from)) = on.zip(from) else {
        return false;
    };
    open(state, pane, spot.block, from)
}

fn open(state: &mut State, pane: PaneId, block: BlockId, from: Rect) -> bool {
    let Some(offers) = blocks::offers(&state.contents, pane, block) else {
        log::error!("a menu was asked of {block:?}, whose header is drawn and which is gone");
        return false;
    };
    let heads = blocks::heads(&state.contents, pane, block);
    // Run again where its shell said the line it ran.
    let again = offers
        .command
        .then(|| offer(BLOCK_RUN_AGAIN, Deed::RunAgain(pane, block)));
    let parts = vec![
        texts(pane, block, offers),
        places(heads),
        again.into_iter().collect(),
    ];
    state.over.hang(Thing::Block(pane, block), parts, from)
}

// A row is offered where the block has that to copy, and both only where
// it has both.
fn texts(pane: PaneId, block: BlockId, offers: BlockOffers) -> Vec<Offer> {
    let BlockOffers { command, output } = offers;
    let rows = [
        (command, BLOCK_COPY_COMMAND, BlockPart::Command),
        (output, BLOCK_COPY_OUTPUT, BlockPart::Output),
        (command && output, BLOCK_COPY_BOTH, BlockPart::Both),
    ];
    let offered = rows.into_iter().filter(|(is_there, ..)| *is_there);
    offered
        .map(|(_, name, part)| offer(name, Deed::CopyBlock(pane, block, part)))
        .collect()
}

// Where its prompt was drawn, as its header says: held from here, so a
// pick copies what the row said. A folder whose name is not text cannot be
// copied as text.
fn places(heads: Option<&Headed>) -> Vec<Offer> {
    let Some(prompt) = heads.map(|heads| &heads.prompt) else {
        return Vec::new();
    };
    let folder = prompt.folder.as_ref();
    let folder = folder.and_then(|folder| str::from_utf8(folder.as_bytes()).ok());
    let branch = prompt.branch.as_ref();
    let branch = branch.map(|branch| String::from_utf8_lossy(branch.as_bytes()).into_owned());
    let rows = [
        folder.map(|folder| offer(BLOCK_COPY_FOLDER, Deed::Copy(folder.to_owned()))),
        branch.map(|branch| Offer {
            name: BLOCK_COPY_BRANCH,
            says: branch.clone(),
            deed: Deed::Copy(branch),
        }),
    ];
    rows.into_iter().flatten().collect()
}

const fn offer(name: &'static str, deed: Deed) -> Offer {
    Offer {
        name,
        says: String::new(),
        deed,
    }
}
