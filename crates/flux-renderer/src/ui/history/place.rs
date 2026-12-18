//! Where the history panel sits, and what it was drawn from. This
//! file keeps the cells. It draws none of them.

use crate::core::CellInstance;
use crate::ui::kit::Screen;
use flux_types::{HistoryPanel, Rect};

/// The panel on screen: its cells, where it sits, and what it was
/// drawn from.
#[derive(Default)]
pub(crate) struct Place {
    /// Its cells. None when the panel is down.
    pub(crate) instances: Vec<CellInstance>,
    /// The top of the first row, the height of each, and how many.
    pub(super) rows: Option<(f32, f32, usize)>,
    /// The whole panel.
    pub(super) rect: Option<Rect>,
    /// What the panel up was drawn from. None draws it again.
    kept: Option<Kept>,
}

/// One drawing: the list, and the screen it was drawn on.
struct Kept {
    panel: HistoryPanel,
    screen: Screen,
}

impl Place {
    /// The glyphs are stale: draw the panel again the next time.
    pub(crate) fn stale(&mut self) {
        self.kept = None;
    }

    /// Whether the panel up was drawn from `panel` on `screen`.
    pub(super) fn same(&self, panel: &HistoryPanel, screen: &Screen) -> bool {
        self.kept
            .as_ref()
            .is_some_and(|kept| kept.panel == *panel && kept.screen == *screen)
    }

    /// Remember this drawing.
    pub(super) fn keep(&mut self, panel: &HistoryPanel, screen: Screen) {
        self.kept = Some(Kept {
            panel: panel.clone(),
            screen,
        });
    }

    /// Take the cells and the places down, and forget the drawing.
    pub(super) fn take_down(&mut self) {
        self.instances.clear();
        self.rows = None;
        self.rect = None;
        self.kept = None;
    }
}
