//! Where the sidebar card sits, and what it was drawn from. This
//! file keeps the cells. It draws none of them.

use crate::core::CellInstance;
use crate::ui::kit::Screen;
use flux_types::{Rect, SidebarCard};

/// The card on screen: its cells, where it sits, and what it was
/// drawn from.
#[derive(Default)]
pub(crate) struct Place {
    /// Its cells. None when the card is down.
    pub(crate) instances: Vec<CellInstance>,
    /// The card's box. None when it is down, or it had no room.
    pub(super) rect: Option<Rect>,
    /// What the card up was drawn from. None draws it again.
    kept: Option<Kept>,
}

/// One drawing: the card, where it was asked to sit, the window, and
/// the screen.
struct Kept {
    card: SidebarCard,
    at: (u32, u32),
    window: (u32, u32),
    screen: Screen,
}

/// What a card is asked to show.
pub(super) struct Asked<'a> {
    pub(super) card: &'a SidebarCard,
    pub(super) left: f32,
    pub(super) top: f32,
    pub(super) window: (u32, u32),
    pub(super) screen: &'a Screen,
}

impl Place {
    /// The glyphs are stale: draw the card again the next time.
    pub(crate) fn stale(&mut self) {
        self.kept = None;
    }

    /// Whether the card up was drawn from `ask`.
    pub(super) fn same(&self, ask: &Asked<'_>) -> bool {
        self.kept.as_ref().is_some_and(|kept| kept.matches(ask))
    }

    /// Remember this drawing. `at` is the left and top, as bits.
    pub(super) fn keep(
        &mut self,
        card: SidebarCard,
        at: (u32, u32),
        window: (u32, u32),
        screen: Screen,
    ) {
        self.kept = Some(Kept {
            card,
            at,
            window,
            screen,
        });
    }

    /// Take the cells and the box down, and forget the drawing.
    pub(super) fn take_down(&mut self) {
        self.instances.clear();
        self.rect = None;
        self.kept = None;
    }
}

impl Kept {
    fn matches(&self, ask: &Asked<'_>) -> bool {
        self.card == *ask.card
            && self.at == (ask.left.to_bits(), ask.top.to_bits())
            && self.window == ask.window
            && self.screen == *ask.screen
    }
}
