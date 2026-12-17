//! The footer strip along the foot of a tab: the shell's folder, its
//! git branch and a count of changes, each a chip, drawn in a rect the
//! app hands over.
//!
//! The app makes the words ([`FooterView`]) and their colors
//! ([`FooterLook`]). Each chip is a box with round corners, its words
//! in the terminal's family, upright, at the UI's size: the terminal's
//! line spacing, weight and slant do not reach it
//! ([`Renderer::footer_height`]). As it draws, it notes each chip's
//! box, and [`Renderer::footer_hit`] answers from that.

mod layout;
mod state;

use crate::atlas::{Icon, ui_line_height};
use crate::renderer::Renderer;
use crate::ui::kit::{Canvas, cut_start_to_cells, cut_to_cells, has_room, measure};
use flux_types::{Color, Point, Rect};
use layout::{ChipPlace, Layout, Wants, strip_height};

pub(crate) use state::Footer;

/// What the strip shows, made by the app.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FooterView {
    /// The chips, left to right.
    pub chips: Vec<Chip>,
}

/// One chip of the strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    /// What it says.
    pub kind: ChipKind,
    /// Its words. A folder too long for its room is cut from its start,
    /// so its last name stays; a branch from its end. Changes are never
    /// cut: shown whole or not at all. Their words are read a word at
    /// a time: one that starts with `+` is drawn as added, one with
    /// `−` as removed, the rest as the count.
    pub text: String,
    /// Under the pointer: marked as a thing to press is.
    pub hovered: bool,
}

/// What a chip says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipKind {
    /// The shell's folder.
    Folder,
    /// Its git branch, or where its head is.
    Branch,
    /// How many files changed and how many lines ("3 · +120 −14").
    Changes,
}

/// The colors of the strip's chips, resolved by the app from the
/// theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FooterLook {
    /// The folder's icon and words.
    pub folder: Color,
    /// The branch's; washed thin, the ground of every chip.
    pub branch: Color,
    /// The changes chip's icon and count.
    pub count: Color,
    /// Its lines added (`+12`).
    pub added: Color,
    /// Its lines removed (`−3`).
    pub removed: Color,
}

impl FooterLook {
    /// The color of a chip's icon and of its plain words.
    const fn of(&self, kind: ChipKind) -> Color {
        match kind {
            ChipKind::Folder => self.folder,
            ChipKind::Branch => self.branch,
            ChipKind::Changes => self.count,
        }
    }
}

/// A look for the strip's own tests: every color the same.
#[cfg(test)]
pub(super) const fn tests_look() -> FooterLook {
    let gray = Color::new(0.5, 0.5, 0.5, 1.0);
    FooterLook {
        folder: gray,
        branch: gray,
        count: gray,
        added: gray,
        removed: gray,
    }
}

/// The size of the chips' words, in pixels, at `scale`.
fn text_size(scale: f32) -> f32 {
    measure::px(measure::LABEL_PT, scale)
}

/// `color` at `alpha`.
const fn thin(color: Color, alpha: f32) -> Color {
    Color::new(color.r, color.g, color.b, alpha)
}

/// The icon before a chip's words.
const fn icon_of(kind: ChipKind) -> Icon {
    match kind {
        ChipKind::Folder => Icon::Folder,
        ChipKind::Branch => Icon::GitBranch,
        ChipKind::Changes => Icon::File,
    }
}

/// A chip's words cut to `cells`: a folder from its start, the rest
/// from its end.
fn cut(chip: &Chip, cells: usize) -> String {
    match chip.kind {
        ChipKind::Folder => cut_start_to_cells(&chip.text, cells),
        ChipKind::Branch | ChipKind::Changes => cut_to_cells(&chip.text, cells),
    }
}

/// How a chip's words are drawn: each run and its color. A folder or
/// a branch is one run, cut to `cells`; the changes a run a word.
fn runs(chip: &Chip, cells: usize, look: &FooterLook) -> Vec<(String, Color)> {
    if chip.kind != ChipKind::Changes {
        return vec![(cut(chip, cells), look.of(chip.kind))];
    }
    change_runs(&chip.text, look)
}

/// The changes `text` (`3 · +120 −14`) a run a word: one that starts
/// with `+` drawn as added, one with `−` as removed, the rest as the
/// count.
pub(crate) fn change_runs(text: &str, look: &FooterLook) -> Vec<(String, Color)> {
    let words: Vec<&str> = text.split(' ').collect();
    let last = words.len().saturating_sub(1);
    words
        .iter()
        .enumerate()
        .map(|(at, word)| {
            let color = if word.starts_with('+') {
                look.added
            } else if word.starts_with('\u{2212}') || word.starts_with('-') {
                look.removed
            } else {
                look.count
            };
            let space = if at < last { " " } else { "" };
            (format!("{word}{space}"), color)
        })
        .collect()
}

/// Paint the strip as `layout` places `view`'s chips: the window's
/// `ground` under it, and each chip that has a place. Says where each
/// chip drawn is.
fn paint(
    canvas: &mut Canvas<'_>,
    layout: &Layout,
    view: &FooterView,
    look: &FooterLook,
    ground: Color,
) -> Vec<(Rect, ChipKind)> {
    canvas.fill(layout.rect, ground);
    let wants: Vec<Wants> = view.chips.iter().map(Wants::of).collect();
    let mut drawn = Vec::new();
    for (chip, place) in view.chips.iter().zip(layout.places(&wants)) {
        if let Some(place) = place {
            paint_chip(canvas, layout, chip, place, look);
            drawn.push((place.rect, chip.kind));
        }
    }
    drawn
}

/// One chip in its place: its box, lit and edged in its color under
/// the pointer; its icon; its words cut to its cells.
fn paint_chip(
    canvas: &mut Canvas<'_>,
    layout: &Layout,
    chip: &Chip,
    place: ChipPlace,
    look: &FooterLook,
) {
    let ChipPlace { rect, cells } = place;
    let color = look.of(chip.kind);
    let (lift, edge) = if chip.hovered {
        (
            measure::FOOTER_HOVER_LIFT,
            thin(color, measure::FOOTER_HOVER_EDGE),
        )
    } else {
        (measure::FOOTER_LIFT, canvas.ui.divider)
    };
    let radius = canvas.pt(measure::FOOTER_RADIUS);
    let outline = canvas.thin_outline(edge);
    canvas.outlined(rect, radius, thin(look.branch, lift), outline);
    let band = crate::ui::kit::Band::of(rect);
    let icon_x = rect.x + layout.inner;
    canvas.icon(
        icon_of(chip.kind),
        Point::new(icon_x, band.center(layout.icon)),
        layout.icon,
        color,
    );
    let (_, line_h) = layout.cell;
    let mut x = icon_x + layout.icon + layout.icon_gap;
    let y = band.center(line_h);
    for (text, color) in runs(chip, cells, look) {
        let line = canvas.code(&text, layout.text_size);
        canvas.draw(&line, x, y, color);
        x += line.width;
    }
}

/// Says that the strip was handed `rect`, which has no room: a
/// caller's mistake, which the strip will not draw.
fn no_room(rect: Rect) {
    log::error!(
        "the footer strip was handed {rect:?}, which has no room: nothing is drawn until it has room"
    );
}

impl Renderer {
    /// The strip's height in pixels at the current UI size and scale:
    /// a line of the chips' words and the room around it. The
    /// terminal's line spacing does not change it.
    pub fn footer_height(&self) -> f32 {
        strip_height(ui_line_height(text_size(self.ui_scale)), self.ui_scale)
    }

    /// Draw the strip in `rect` in `look`'s colors, or with `None`
    /// draw none. Painted
    /// over the panes and their frames, under the sidebar. A rect with
    /// no width or height, or not a number, is a mistake: the strip is
    /// taken down, and it is logged when the rect comes to have no
    /// room, not again until it has had room. Set as it was last time,
    /// on a screen that has not changed, the strip is left as it is
    /// and nothing is sent again.
    pub fn set_footer(&mut self, view: Option<&FooterView>, rect: Rect, look: FooterLook) {
        let room = has_room(rect);
        if view.is_some() && self.footer.lost_room(room) {
            no_room(rect);
        }
        let Some(view) = view.filter(|_| room) else {
            if self.footer.take_down() {
                self.send_footer();
            }
            return;
        };
        let screen = self.screen();
        if self.footer.is_of(view, look, rect, &screen) {
            return;
        }
        let (scale, size) = (self.ui_scale, text_size(self.ui_scale));
        let mut instances = std::mem::take(&mut self.footer.instances);
        instances.clear();
        let mut canvas = self.canvas(&screen.ui, &mut instances);
        // Monospace: one letter's width is every cell's.
        let cell = (canvas.code("0", size).width, ui_line_height(size));
        let layout = Layout::new(rect, scale, cell, size);
        let chips = paint(&mut canvas, &layout, view, &look, screen.ground);
        self.footer.instances = instances;
        self.footer.keep(rect, chips, (view.clone(), look, screen));
        self.send_footer();
    }

    /// Which chip, as last drawn, the point (`x`, `y`) is over, if any.
    pub fn footer_hit(&self, x: f32, y: f32) -> Option<ChipKind> {
        self.footer.hit(x, y)
    }

    /// Send the lists to the GPU again for a strip that changed.
    fn send_footer(&mut self) {
        self.footer.sent.count();
        self.rebuild_combined_buffer();
    }

    /// How many times the strip has sent the lists to the GPU again.
    /// For tests: a strip set as it was sends nothing.
    #[doc(hidden)]
    pub const fn footer_sent(&self) -> u64 {
        self.footer.sent.total()
    }
}
