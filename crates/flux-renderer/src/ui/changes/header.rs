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
use crate::ui::kit::{Band, Outline, between, centered, cut_to_cells, measure};
use flux_types::cells::{char_cells, str_cells};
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

/// The cells a path keeps while it can: its last part, the file's
/// own name, whole, after the `…` that says the rest was cut. All of
/// it when it is no longer than that.
pub(super) fn least_of_path(path: &str) -> usize {
    let bare = path.trim_end_matches('/');
    let name = match bare.rsplit_once('/') {
        Some((_, name)) => name,
        None => bare,
    };
    // A `/` after the name, as git ends a folder's, goes with it.
    let name_cells = str_cells(name) + path.len().saturating_sub(bare.len());
    let whole = str_cells(path);
    if name_cells < whole {
        (name_cells + 1).min(whole)
    } else {
        whole
    }
}

/// `text` in at most `cells` cells, its start given up for a `…`
/// when it is too long, so a path keeps its file's name. A wide
/// character is kept whole or not at all.
pub(super) fn cut_start_to_cells(text: &str, cells: usize) -> String {
    if str_cells(text) <= cells {
        return text.to_string();
    }
    if cells == 0 {
        return String::new();
    }
    let mut kept = Vec::new();
    let mut used = 0;
    for character in text.chars().rev() {
        let wide = char_cells(character);
        if used + wide > cells - 1 {
            break;
        }
        used += wide;
        kept.push(character);
    }
    // A mark that joins the character before it goes with it.
    while kept
        .last()
        .is_some_and(|character| char_cells(*character) == 0)
    {
        kept.pop();
    }
    std::iter::once('…').chain(kept.into_iter().rev()).collect()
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

    /// The faint mark behind a chevron or a button under the pointer:
    /// the `words` color, washed thin, so it shows on any band.
    fn wash(&mut self, rect: Rect, words: Color) {
        let thin = Color::new(words.r, words.g, words.b, measure::CHANGES_HOVER_WASH);
        let radius = self.canvas.pt(measure::CHANGES_BUTTON_RADIUS);
        self.canvas.rounded(rect, radius, thin);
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
            self.wash(rect, words);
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
            self.wash(rect, words);
        }
        self.centered_icon(icon, rect, words);
        self.hit(rect, hit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_too_long_keeps_its_end() {
        for (path, cells, want) in [
            ("src/main.rs", 20, "src/main.rs"),
            ("src/main.rs", 11, "src/main.rs"),
            ("src/main.rs", 10, "…c/main.rs"),
            ("src/ui/changes/rows.rs", 12, "…ges/rows.rs"),
            ("src/main.rs", 1, "…"),
            ("src/main.rs", 0, ""),
            ("", 0, ""),
            // A wide character is two cells, kept whole or not at all.
            ("docs/\u{65e5}\u{672c}.md", 8, "…\u{65e5}\u{672c}.md"),
            ("docs/\u{65e5}\u{672c}.md", 7, "…\u{672c}.md"),
            ("docs/\u{65e5}\u{672c}.md", 6, "…\u{672c}.md"),
            ("docs/\u{65e5}\u{672c}.md", 5, "….md"),
            // A joining accent is not kept without its letter.
            ("cafe\u{301}", 1, "…"),
            ("cafe\u{301}", 2, "…e\u{301}"),
            ("cafe\u{301}", 3, "…fe\u{301}"),
        ] {
            assert_eq!(cut_start_to_cells(path, cells), want, "{path:?} in {cells}");
        }
    }

    #[test]
    fn a_path_keeps_its_files_name() {
        for (path, least) in [
            ("src/main.rs", 8),
            ("main.rs", 7),
            ("a/b.rs", 5),
            ("crates/flux-renderer/src/ui/changes.rs", 11),
            ("docs/", 5),
            ("old/docs/", 6),
            ("/", 1),
            ("", 0),
            ("docs/\u{65e5}\u{672c}.md", 8),
        ] {
            assert_eq!(least_of_path(path), least, "{path:?}");
            let kept = cut_start_to_cells(path, least);
            let name = path.trim_end_matches('/').rsplit('/').next().unwrap();
            assert!(kept.contains(name), "{path:?} keeps {name:?}: {kept:?}");
        }
    }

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
