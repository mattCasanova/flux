//! What keys, presses and the wheel do to the column: move the
//! selection, fold a card, scroll, or hand the app something to do.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

use flux_types::ChangesHit;

use super::{Column, ColumnKey, Did};

impl ColumnKey {
    /// Whether it moves, scrolls or folds: on a column with no room on
    /// screen, such a key does nothing.
    const fn needs_room(self) -> bool {
        match self {
            Self::Down
            | Self::Up
            | Self::Toggle
            | Self::Fold
            | Self::Unfold
            | Self::PageDown
            | Self::PageUp
            | Self::LineDown
            | Self::LineUp
            | Self::Home
            | Self::End => true,
            Self::Open | Self::CopyPath | Self::Refresh | Self::Back => false,
        }
    }
}

/// What a press on a card does once it has selected the card.
#[derive(Clone, Copy, Debug)]
enum Press {
    Select,
    Fold,
    Open,
    CopyPath,
}

impl Column {
    /// Act on `key`, with `fits` rows on screen.
    #[must_use]
    pub fn key(&mut self, key: ColumnKey, fits: usize) -> Did {
        if fits == 0 && key.needs_room() {
            return Did::Nothing;
        }
        let page = fits.saturating_sub(1).max(1);
        let top = self.top(fits);
        match key {
            ColumnKey::Down => self.select_next(true, fits),
            ColumnKey::Up => self.select_next(false, fits),
            ColumnKey::Toggle => self.fold_selected(None),
            ColumnKey::Fold => self.fold_selected(Some(true)),
            ColumnKey::Unfold => self.fold_selected(Some(false)),
            ColumnKey::PageDown => self.scroll_to(top.saturating_add(page), fits),
            ColumnKey::PageUp => self.scroll_to(top.saturating_sub(page), fits),
            ColumnKey::LineDown => self.scroll_to(top.saturating_add(1), fits),
            ColumnKey::LineUp => self.scroll_to(top.saturating_sub(1), fits),
            ColumnKey::Home => self.scroll_to(0, fits),
            ColumnKey::End => self.scroll_to(self.total, fits),
            ColumnKey::Open => self.with_selected(Did::Open),
            ColumnKey::CopyPath => self.with_selected(Did::CopyPath),
            ColumnKey::Refresh => Did::Refresh,
            ColumnKey::Back => Did::Back,
        }
    }

    /// Act on a press the renderer found on the view last made. The
    /// card is read through that view's cards, so a list that came
    /// since cannot aim the press at another file; a card gone since
    /// takes no press.
    #[must_use]
    pub fn press(&mut self, hit: ChangesHit) -> Did {
        let (number, press) = match hit {
            ChangesHit::Outside | ChangesHit::Column => return Did::Nothing,
            ChangesHit::Header(number)
            | ChangesHit::Line(number, _)
            | ChangesHit::Hunk(number)
            | ChangesHit::Fold(number)
            | ChangesHit::More(number) => (number, Press::Select),
            ChangesHit::Chevron(number) => (number, Press::Fold),
            ChangesHit::Open(number) => (number, Press::Open),
            ChangesHit::CopyPath(number) => (number, Press::CopyPath),
        };
        let Some(at) = self.drawn_card(number) else {
            return Did::Nothing;
        };
        let moved = self.selected != Some(at);
        self.selected = Some(at);
        if moved {
            self.made_for = None;
        }
        match press {
            Press::Select if moved => Did::Redraw,
            Press::Select => Did::Nothing,
            Press::Fold => self.fold_selected(None),
            Press::Open => self.with_selected(Did::Open),
            Press::CopyPath => self.with_selected(Did::CopyPath),
        }
    }

    /// Scroll by `rows` (down when more than 0), with `fits` rows on
    /// screen; no further than the top and the last screen.
    #[must_use]
    pub fn wheel(&mut self, rows: isize, fits: usize) -> Did {
        if fits == 0 {
            return Did::Nothing;
        }
        let top = self.top(fits);
        let to = if rows < 0 {
            top.saturating_sub(rows.unsigned_abs())
        } else {
            top.saturating_add(rows.unsigned_abs())
        };
        self.scroll_to(to, fits)
    }

    /// Put row `row` at the top, or the last screen's top if it is
    /// below that.
    fn scroll_to(&mut self, row: usize, fits: usize) -> Did {
        let row = row.min(self.total.saturating_sub(fits));
        if row == self.top(fits) {
            return Did::Nothing;
        }
        self.set_top(row);
        Did::Redraw
    }

    /// Select the next card, or the one before; its header comes to
    /// the top when it is off screen.
    fn select_next(&mut self, forward: bool, fits: usize) -> Did {
        let Some(at) = self.selected else {
            return Did::Nothing;
        };
        let next = if forward {
            at.checked_add(1)
        } else {
            at.checked_sub(1)
        };
        let Some((next, card)) = next.and_then(|next| Some((next, self.cards.get(next)?))) else {
            return Did::Nothing;
        };
        let header = self.first_row(next) + card.header_row();
        let top = self.top(fits);
        self.selected = Some(next);
        self.made_for = None;
        if header < top || header >= top + fits {
            self.set_top(header);
        }
        Did::Redraw
    }

    /// Fold the selected card away, or back: to `to`, or the other way
    /// from how it is. It is then the person's: a long diff no longer
    /// folds itself.
    fn fold_selected(&mut self, to: Option<bool>) -> Did {
        let Some(at) = self.selected else {
            return Did::Nothing;
        };
        let Some(card) = self.cards.get_mut(at) else {
            log::error!("changes column: card {at} is selected, and there is no such card");
            return Did::Nothing;
        };
        let folded = match to {
            Some(folded) => folded,
            None => !card.folded,
        };
        if folded == card.folded {
            return Did::Nothing;
        }
        card.touched = true;
        self.set_folded(at, folded);
        self.settle();
        Did::Redraw
    }

    /// `did` with the selected card's path, from the repository's root;
    /// nothing with no card selected.
    fn with_selected(&self, did: fn(PathBuf) -> Did) -> Did {
        match self.selected.and_then(|at| self.cards.get(at)) {
            Some(card) => did(PathBuf::from(OsStr::from_bytes(card.entry.path.as_bytes()))),
            None => Did::Nothing,
        }
    }

    /// The card numbered `number` in the view last made, if it is still
    /// in the list.
    fn drawn_card(&self, number: usize) -> Option<usize> {
        let Some(key) = self.drawn.get(number) else {
            log::error!(
                "changes column: a press on card {number}, and the view had {} cards",
                self.drawn.len()
            );
            return None;
        };
        let at = self.cards.iter().position(|card| card.key == *key);
        if at.is_none() {
            log::debug!(
                "changes column: a press on {}, which left the list since it was drawn",
                key.path.shown()
            );
        }
        at
    }
}
