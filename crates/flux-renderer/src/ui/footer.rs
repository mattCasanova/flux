//! The footer strip along the foot of a tab: the shell's folder, its
//! git branch and a count of changes, each a chip, drawn in a rect the
//! app hands over.
//!
//! The app makes the words ([`FooterView`]); the colors are the
//! chrome's. The strip is one row of the UI high
//! ([`Renderer::footer_height`]), in the terminal's font. As it draws,
//! it notes each chip's box, and [`Renderer::footer_hit`] answers from
//! that.

mod layout;
mod state;

use crate::atlas::{GlyphStyle, Icon};
use crate::renderer::Renderer;
use crate::ui::kit::{Canvas, cut_start_to_cells, cut_to_cells, has_room};
use flux_types::{Point, Rect};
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
    /// cut: shown whole or not at all.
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

/// Paint the strip as `layout` places `view`'s chips: its ground, the
/// hairline along its top, and each chip that has a place. Says where
/// each chip drawn is.
fn paint(
    canvas: &mut Canvas<'_>,
    layout: &Layout,
    view: &FooterView,
    style: GlyphStyle,
) -> Vec<(Rect, ChipKind)> {
    let ui = canvas.ui;
    let rect = layout.rect;
    canvas.fill(rect, ui.tab_bg);
    let hair = canvas.hairline().min(rect.height);
    canvas.fill(Rect::new(rect.x, rect.y, rect.width, hair), ui.divider);
    let wants: Vec<Wants> = view.chips.iter().map(Wants::of).collect();
    let mut drawn = Vec::new();
    for (chip, place) in view.chips.iter().zip(layout.places(&wants)) {
        if let Some(place) = place {
            paint_chip(canvas, layout, chip, place, style);
            drawn.push((place.rect, chip.kind));
        }
    }
    drawn
}

/// One chip in its place: the mark under the pointer, its icon, its
/// words cut to its cells.
fn paint_chip(
    canvas: &mut Canvas<'_>,
    layout: &Layout,
    chip: &Chip,
    place: ChipPlace,
    style: GlyphStyle,
) {
    let words = canvas.ui.tab_text;
    let ChipPlace { rect, cells } = place;
    if chip.hovered {
        canvas.wash(rect, words);
    }
    let band = crate::ui::kit::Band::of(rect);
    let icon_x = rect.x + layout.inner;
    canvas.icon(
        icon_of(chip.kind),
        Point::new(icon_x, band.center(layout.icon)),
        layout.icon,
        words,
    );
    let (_, cell_h) = layout.cell;
    let text_at = Point::new(icon_x + layout.icon + layout.icon_gap, band.center(cell_h));
    canvas.mono(&cut(chip, cells), style, text_at, words);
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
    /// a row of the UI that holds a line of the terminal's font.
    pub fn footer_height(&self) -> f32 {
        strip_height(self.atlas.cell_height, self.ui_scale)
    }

    /// Draw the strip in `rect`, or with `None` draw none. Painted
    /// over the panes and their frames, under the sidebar. A rect with
    /// no width or height, or not a number, is a mistake: the strip is
    /// taken down, and it is logged when the rect comes to have no
    /// room, not again until it has had room. Set as it was last time,
    /// on a screen that has not changed, the strip is left as it is
    /// and nothing is sent again.
    pub fn set_footer(&mut self, view: Option<&FooterView>, rect: Rect) {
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
        if self.footer.is_of(view, rect, &screen) {
            return;
        }
        let layout = Layout::new(rect, self.ui_scale, screen.cell);
        let mut instances = std::mem::take(&mut self.footer.instances);
        instances.clear();
        let mut canvas = self.canvas(&screen.ui, &mut instances);
        let chips = paint(&mut canvas, &layout, view, screen.style);
        self.footer.instances = instances;
        self.footer.keep(rect, chips, (view.clone(), screen));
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
