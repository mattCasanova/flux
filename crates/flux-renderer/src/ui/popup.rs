//! The completion menu and its detail card.
//!
//! The menu is a floating card above the cursor: each row an icon,
//! the name, and the kind in words. Built from the kit, in two
//! fonts: a name is in the terminal's own (it is what will be typed
//! into the input box under it), the kind in the UI font. Beside it
//! a second card says more about the row stood on.

mod book;
mod detail;
mod hit;
mod menu;

pub(crate) use book::Book;
pub use hit::AutocompleteHit;

use crate::renderer::Renderer;
use crate::ui::kit::{Span, list_row_height, measure};
use detail::DetailCard;
use flux_types::{MenuStrip, Rect, num};
use menu::Menu;

/// Where the completion menu is on screen, while it is up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MenuPlace {
    /// Its rows: the box they fill, the height of one, how many.
    rows: Option<(Rect, f32, usize)>,
    /// The whole card.
    rect: Option<Rect>,
    /// The card beside it, if one is shown.
    detail_rect: Option<Rect>,
    /// The find bar, when it has the place the menu uses.
    pub(crate) find: Option<Rect>,
}

impl MenuPlace {
    /// No menu on screen.
    pub(crate) const fn new() -> Self {
        Self {
            rows: None,
            rect: None,
            detail_rect: None,
            find: None,
        }
    }
}

impl Renderer {
    /// Show the completion menu above or below the cursor, as
    /// asked. With no candidates there is no menu.
    ///
    /// The same menu, while it is still up, on the same screen, is
    /// left as it is. One the find bar has taken down is drawn
    /// again: the two share a list and never show together.
    pub fn set_autocomplete_popup(&mut self, asked: &MenuStrip) {
        let screen = self.screen();
        let frame = (self.gpu.surface_config.width, self.atlas.baseline_offset);
        if self.menu.rect.is_some() && self.menu_book.same(asked, frame, &screen) {
            return;
        }
        self.paint_autocomplete_popup(asked);
        self.menu_book
            .keep(asked, (frame.0, frame.1.to_bits()), screen);
    }

    /// Draw `asked` and remember where the menu and its card went.
    fn paint_autocomplete_popup(&mut self, asked: &MenuStrip) {
        let mut instances = std::mem::take(&mut self.popup_instances);
        instances.clear();
        self.forget_menu();
        if !asked.candidates.is_empty() {
            let row_h = list_row_height(self.ui_scale);
            let ui = self.ui.clone();
            let window_w = num::f32_from_u32(self.gpu.surface_config.width);
            let mut canvas = self.canvas(&ui, &mut instances);
            if let Some(menu) = Menu::place(&mut canvas, asked, row_h) {
                menu.draw(&mut canvas, &asked.candidates, asked.selected);
                // The card beside it, level with the lit row, where
                // a side has room for it.
                let lit_row = asked.selected.min(asked.candidates.len() - 1);
                let bounds = Span::new(asked.pane_x, window_w);
                let card = asked.detail.as_ref().and_then(|about| {
                    DetailCard::place(&mut canvas, about, &menu, lit_row, bounds)
                });
                if let (Some(card), Some(about)) = (&card, asked.detail.as_ref()) {
                    card.draw(&mut canvas, about);
                }
                self.menu = MenuPlace {
                    rows: Some(menu.rows()),
                    rect: Some(menu.rect),
                    detail_rect: card.map(|card| card.rect),
                    find: None,
                };
            }
        }
        self.popup_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Forget where the completion menu and its card were.
    pub(crate) const fn forget_menu(&mut self) {
        self.menu = MenuPlace::new();
    }

    /// How many rows of the completion menu fit in `room` pixels:
    /// from the top of the panes to the cursor's row for a menu
    /// above it, from under that row to the bottom of the window
    /// for one below. The app gives no more: a taller menu would
    /// cover the line being typed, or run off the window.
    pub fn autocomplete_fit(&self, room: f32) -> usize {
        let row_h = list_row_height(self.ui_scale);
        let frame = (self.px(measure::MENU_PAD) + self.px(measure::MENU_MARGIN)) * 2.0;
        num::usize_from_f32(((room - frame) / row_h).floor().max(0.0))
    }

    /// The whole card of the completion menu, if it is up.
    pub const fn autocomplete_rect(&self) -> Option<Rect> {
        self.menu.rect
    }

    /// Which row of the completion menu is at (`x`, `y`), if the
    /// menu is up and the point is on one.
    pub fn autocomplete_row_at(&self, x: f32, y: f32) -> Option<usize> {
        let (rows, row_h, count) = self.menu.rows?;
        if x < rows.x || x >= rows.x + rows.width || y < rows.y {
            return None;
        }
        let index = num::usize_from_f32((y - rows.y) / row_h);
        (index < count).then_some(index)
    }

    /// The rows of the completion menu on screen: the box they fill,
    /// the height of each, and how many. `None` when it is not up.
    pub const fn autocomplete_rows(&self) -> Option<(Rect, f32, usize)> {
        self.menu.rows
    }

    /// Where the card beside the completion menu is, if it is shown.
    pub const fn autocomplete_detail_rect(&self) -> Option<Rect> {
        self.menu.detail_rect
    }

    /// Hide the autocomplete popup.
    pub fn hide_autocomplete_popup(&mut self) {
        self.forget_menu();
        if !self.popup_instances.is_empty() {
            self.popup_instances.clear();
            self.rebuild_combined_buffer();
        }
    }
}
