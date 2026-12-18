//! What the completion menu was drawn from, so the same one is not
//! sent again. This file keeps none of the cells.

use crate::ui::kit::Screen;
use flux_types::{MenuDetail, MenuSide, MenuStrip, PopupKind};

/// What the menu up was drawn from. None draws it again.
#[derive(Default)]
pub(crate) struct Book {
    kept: Option<Kept>,
}

/// One drawing of the menu.
struct Kept {
    candidates: Vec<(String, PopupKind)>,
    selected: usize,
    pane: (u32, u32),
    col: usize,
    row_y: u32,
    side: MenuSide,
    count: Option<(usize, usize)>,
    band: (u32, u32),
    detail: Option<MenuDetail>,
    window: u32,
    baseline: u32,
    screen: Screen,
}

impl Book {
    /// The glyphs are stale: draw the menu again the next time.
    pub(crate) fn stale(&mut self) {
        self.kept = None;
    }

    /// Whether the menu up was drawn from `asked`, in a window
    /// `frame.0` wide, with the glyph baseline `frame.1`, on
    /// `screen`.
    pub(super) fn same(&self, asked: &MenuStrip, frame: (u32, f32), screen: &Screen) -> bool {
        let Some(kept) = &self.kept else {
            return false;
        };
        let place = (
            asked.pane_x.to_bits(),
            asked.pane_w.to_bits(),
            asked.row_y.to_bits(),
            asked.band.0.to_bits(),
            asked.band.1.to_bits(),
        );
        kept.candidates == asked.candidates
            && kept.selected == asked.selected
            && kept.pane == (place.0, place.1)
            && kept.col == asked.col
            && kept.row_y == place.2
            && kept.side == asked.side
            && kept.count == asked.count
            && kept.band == (place.3, place.4)
            && kept.detail == asked.detail
            && kept.window == frame.0
            && kept.baseline == frame.1.to_bits()
            && kept.screen == *screen
    }

    /// Remember this drawing. `frame` is the window's width and the
    /// glyph baseline, as bits.
    pub(super) fn keep(&mut self, asked: &MenuStrip, frame: (u32, u32), screen: Screen) {
        self.kept = Some(Kept {
            candidates: asked.candidates.clone(),
            selected: asked.selected,
            pane: (asked.pane_x.to_bits(), asked.pane_w.to_bits()),
            col: asked.col,
            row_y: asked.row_y.to_bits(),
            side: asked.side,
            count: asked.count,
            band: (asked.band.0.to_bits(), asked.band.1.to_bits()),
            detail: asked.detail.clone(),
            window: frame.0,
            baseline: frame.1,
            screen,
        });
    }
}
