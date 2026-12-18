//! What a column, as last drawn, holds: its cells, the place of each
//! thing on it that can be pressed, noted as it was drawn, and what
//! it was drawn from. A hit is answered from these places, so it says
//! what is on screen, not what the view asked for. And the columns of
//! every surface, by its id.

use super::{ChangesHit, ChangesLook, ChangesView};
use crate::core::CellInstance;
use crate::ui::kit::{Screen, Sends};
use flux_types::{Node, Rect};
use std::collections::{BTreeMap, BTreeSet};

/// The column of each surface that shows one, by the surface's id;
/// the surfaces last handed a rect with no room; and how many times
/// the columns have sent the lists to the GPU again.
#[derive(Default)]
pub(crate) struct Columns {
    drawn: BTreeMap<u64, Drawn>,
    squeezed: BTreeSet<u64>,
    sent: Sends,
}

impl Columns {
    /// Every column, in the order of the ids: the order they are
    /// painted in.
    pub(crate) fn drawn(&self) -> impl Iterator<Item = &Drawn> {
        self.drawn.values()
    }

    /// Forget every column and every surface.
    pub(crate) fn clear(&mut self) {
        self.drawn.clear();
        self.squeezed.clear();
    }

    /// Forget surface `id`: its column, and whether it had room.
    pub(crate) fn forget(&mut self, id: u64) {
        self.drawn.remove(&id);
        self.squeezed.remove(&id);
    }

    /// Take down the column of surface `id`, saying what it was.
    pub(super) fn remove(&mut self, id: u64) -> Option<Drawn> {
        self.drawn.remove(&id)
    }

    /// Note whether surface `id` was handed a rect with `room`. True
    /// when it has none now and had some before, or was never handed
    /// one: the one time to say so, not at every frame after.
    pub(super) fn lost_room(&mut self, id: u64, room: bool) -> bool {
        if room {
            self.squeezed.remove(&id);
            false
        } else {
            self.squeezed.insert(id)
        }
    }

    pub(super) fn get(&self, id: u64) -> Option<&Drawn> {
        self.drawn.get(&id)
    }

    pub(super) fn insert(&mut self, id: u64, column: Drawn) {
        self.drawn.insert(id, column);
    }

    /// Every glyph placed so far is stale: each column is drawn
    /// again the next time it is set, whatever it is set to.
    pub(crate) fn forget_glyphs(&mut self) {
        for column in self.drawn.values_mut() {
            column.from = None;
        }
    }

    /// Note that a column sent the lists to the GPU again.
    pub(super) const fn count_sent(&mut self) {
        self.sent.count();
    }

    pub(super) const fn sent(&self) -> u64 {
        self.sent.total()
    }
}

/// What a column is asked to show, borrowed from the caller.
pub(super) struct Asked<'a> {
    pub(super) view: &'a ChangesView,
    pub(super) rect: Rect,
    pub(super) look: ChangesLook,
    pub(super) screen: &'a Screen,
}

/// What a column was drawn from, but its rect: kept to tell whether
/// it is asked for again.
pub(super) struct DrawnFrom {
    view: ChangesView,
    look: ChangesLook,
    screen: Screen,
}

impl Asked<'_> {
    /// What is asked, to keep with the column drawn from it.
    pub(super) fn owned(&self) -> DrawnFrom {
        DrawnFrom {
            view: self.view.clone(),
            look: self.look,
            screen: self.screen.clone(),
        }
    }
}

/// One surface's column as last drawn.
pub(crate) struct Drawn {
    /// Its cells, painted over the panes.
    pub(crate) instances: Vec<CellInstance>,
    /// The rect it was drawn in.
    rect: Rect,
    /// The column, and each place on it that can be pressed. A later
    /// child lies over an earlier one. A child's rect is inside the
    /// column, not the window.
    places: Node<ChangesHit>,
    /// What it was drawn from; `None` once its glyphs went stale.
    from: Option<DrawnFrom>,
}

impl Drawn {
    /// A column of `instances` and `hits`, drawn in `rect` from
    /// `from`. Each hit's rect is in window coordinates, as it was
    /// drawn, and is stored inside the column.
    pub(super) fn new(
        instances: Vec<CellInstance>,
        hits: Vec<(Rect, ChangesHit)>,
        rect: Rect,
        from: DrawnFrom,
    ) -> Self {
        Self {
            instances,
            rect,
            places: column_places(rect, hits),
            from: Some(from),
        }
    }

    /// Whether this column was drawn from what is `asked`, so drawing
    /// it again would change nothing.
    pub(super) fn is_of(&self, asked: &Asked<'_>) -> bool {
        self.rect == asked.rect
            && self.from.as_ref().is_some_and(|from| {
                from.look == asked.look && from.screen == *asked.screen && from.view == *asked.view
            })
    }

    /// What the point (`x`, `y`) is over: outside the rect, nothing
    /// there is; inside, the last place drawn that holds it, else the
    /// column itself. A place holds its left and top edges, not its
    /// right and bottom ones.
    pub(crate) fn hit(&self, x: f32, y: f32) -> ChangesHit {
        match self.places.hit(x, y) {
            Some(hit) => *hit,
            None => ChangesHit::Outside,
        }
    }
}

/// The column as a parent, and each pressable place as a child.
///
/// `hits` are in window coordinates, in the order they were drawn.
/// A child is stored inside the column: its origin is the column's
/// top-left. The last child is the one in front.
fn column_places(rect: Rect, hits: Vec<(Rect, ChangesHit)>) -> Node<ChangesHit> {
    let mut column = Node::new(rect, Some(ChangesHit::Column));
    for (place, hit) in hits {
        column.push(Node::new(
            Rect::new(
                place.x - rect.x,
                place.y - rect.y,
                place.width,
                place.height,
            ),
            Some(hit),
        ));
    }
    column
}

/// The card a hit is on, if it is on one.
pub(super) const fn card_of(hit: ChangesHit) -> Option<usize> {
    match hit {
        ChangesHit::Header(card)
        | ChangesHit::Chevron(card)
        | ChangesHit::Open(card)
        | ChangesHit::CopyPath(card)
        | ChangesHit::Line(card, _)
        | ChangesHit::Hunk(card)
        | ChangesHit::Fold(card)
        | ChangesHit::More(card) => Some(card),
        ChangesHit::Outside | ChangesHit::Column => None,
    }
}

#[cfg(test)]
mod tests;
