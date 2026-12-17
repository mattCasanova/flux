//! A card's header: its band, the chevron, the mark of what happened
//! to the file, the path cut from its start, the note, the counts,
//! and on the selected or hovered card its copy-path and Open
//! buttons. Each part is drawn only where the layout gives it room,
//! and each that can be pressed is noted as it is drawn.

use super::hits::card_of;
use super::layout::{HeaderPlace, HeaderWants};
use super::paint::Painter;
use super::{ChangeMark, ChangesHit, ChangesLook};
use crate::atlas::Icon;
use crate::ui::kit::{
    Band, Outline, between, centered, cut_start_to_cells, cut_to_cells, least_of_path, measure,
};
use flux_types::cells::str_cells;
use flux_types::{Color, Point, Rect};

/// A header row as the view gives it.
pub(super) struct HeaderRow<'r> {
    pub(super) card: usize,
    pub(super) path: &'r str,
    pub(super) mark: ChangeMark,
    /// Lines added and removed.
    pub(super) counts: (usize, usize),
    pub(super) collapsed: bool,
    pub(super) selected: bool,
    pub(super) note: Option<&'r str>,
}

/// The letter for `mark`, and its color in `look`.
const fn mark_letter(mark: ChangeMark, look: &ChangesLook) -> (&'static str, Color) {
    match mark {
        ChangeMark::Modified => ("M", look.changed),
        ChangeMark::Added => ("A", look.added),
        ChangeMark::Deleted => ("D", look.removed),
        ChangeMark::Renamed => ("R", look.changed),
        ChangeMark::Copied => ("C", look.changed),
        ChangeMark::TypeChanged => ("T", look.changed),
        ChangeMark::Untracked => ("?", look.added),
        ChangeMark::Conflicted => ("U", look.removed),
    }
}

/// The counts as they are shown, added then removed, or `None` when
/// both are 0.
fn counts_words((added, removed): (usize, usize)) -> Option<(String, String)> {
    (added > 0 || removed > 0).then(|| (format!("+{added}"), format!("\u{2212}{removed}")))
}

impl Painter<'_, '_> {
    /// One card's header in `band`.
    pub(super) fn header(&mut self, header: &HeaderRow<'_>, band: Band) {
        let counts = counts_words(header.counts);
        let counts_cells = match &counts {
            Some((added, removed)) => str_cells(added) + 1 + str_cells(removed),
            None => 0,
        };
        let wants = HeaderWants {
            path: str_cells(header.path),
            name: least_of_path(header.path),
            note: match header.note {
                Some(note) => str_cells(note),
                None => 0,
            },
            counts: counts_cells,
        };
        let place = self.layout.header(band, wants);
        let hovered = card_of(self.look.hover) == Some(header.card);
        let words = self.header_band(place.row, header.selected, hovered);
        self.hit(place.row, ChangesHit::Header(header.card));
        if let Some(chevron) = place.chevron {
            self.chevron(chevron, header, words);
        }
        self.header_words(&place, header, band, words);
        if let Some((added, removed)) = counts
            && let Some(x) = place.counts_x
        {
            self.mono(&added, x, band.top, self.look.added);
            let after = x + self.layout.cells_wide(str_cells(&added) + 1);
            self.mono(&removed, after, band.top, self.look.removed);
        }
        if (header.selected || hovered)
            && let Some((copy, open)) = place.buttons
        {
            self.button(copy, Icon::Copy, ChangesHit::CopyPath(header.card), words);
            self.button(open, Icon::File, ChangesHit::Open(header.card), words);
        }
    }

    /// The header's band across the card: the selected card's in the
    /// chosen row's color, ringed in the accent; the hovered card's
    /// lighter than the rest; the rest with a hair of the card's body
    /// along its top, so two headers one under the other are two.
    /// Says the color its words are drawn in.
    fn header_band(&mut self, row: Rect, selected: bool, hovered: bool) -> Color {
        let ui = self.canvas.ui;
        if selected {
            let ring = Outline {
                width: self.canvas.pt(measure::FOCUS_RING),
                color: ui.accent,
            };
            self.canvas.outlined(row, 0.0, ui.popup_selected_bg, ring);
            return ui.popup_selected_text;
        }
        let band = if hovered {
            ui.popup_selected_bg
        } else {
            between(ui.popup_bg, ui.popup_selected_bg)
        };
        self.canvas.fill(row, band);
        let hair = self.canvas.hairline();
        self.canvas
            .fill(Rect::new(row.x, row.y, row.width, hair), ui.popup_bg);
        ui.input_text
    }

    /// `icon` in the middle of `rect`, in the header's `words` color.
    fn centered_icon(&mut self, icon: Icon, rect: Rect, words: Color) {
        let side = self.layout.icon;
        let at = Point::new(
            centered(rect.x, rect.width, side),
            centered(rect.y, rect.height, side),
        );
        self.canvas.icon(icon, at, side, words);
    }

    /// The chevron in `rect`: down while the card is open, right
    /// while it is folded; marked while the pointer is on it.
    fn chevron(&mut self, rect: Rect, header: &HeaderRow<'_>, words: Color) {
        let hit = ChangesHit::Chevron(header.card);
        if self.look.hover == hit {
            self.canvas.wash(rect, words);
        }
        let icon = if header.collapsed {
            Icon::ChevronRight
        } else {
            Icon::ChevronDown
        };
        self.centered_icon(icon, rect, words);
        self.hit(rect, hit);
    }

    /// The mark, the path and the note, each cut to the cells it has.
    fn header_words(
        &mut self,
        place: &HeaderPlace,
        header: &HeaderRow<'_>,
        band: Band,
        words: Color,
    ) {
        if let Some(x) = place.mark_x {
            let (letter, color) = mark_letter(header.mark, &self.look);
            self.mono(letter, x, band.top, color);
        }
        let path = cut_start_to_cells(header.path, place.path_cells);
        self.mono(&path, place.path_x, band.top, words);
        if let (Some(note), Some((x, cells))) = (header.note, place.note) {
            let dim = self.canvas.ui.input_dim;
            self.mono(&cut_to_cells(note, cells), x, band.top, dim);
        }
    }

    /// A button with `icon` on it, which is `hit` when pressed:
    /// marked while the pointer is on it.
    fn button(&mut self, rect: Rect, icon: Icon, hit: ChangesHit, words: Color) {
        if self.look.hover == hit {
            self.canvas.wash(rect, words);
        }
        self.centered_icon(icon, rect, words);
        self.hit(rect, hit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_shown_unless_both_are_none() {
        assert_eq!(counts_words((0, 0)), None);
        assert_eq!(
            counts_words((6, 3)),
            Some(("+6".to_string(), "\u{2212}3".to_string()))
        );
        assert_eq!(
            counts_words((0, 12)),
            Some(("+0".to_string(), "\u{2212}12".to_string()))
        );
    }
}
