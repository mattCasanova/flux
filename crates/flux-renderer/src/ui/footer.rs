//! The footer strip along the foot of a tab: the shell's folder, its
//! git branch and a count of changes, each a chip. The scene carries
//! the words, the colors and where the strip sits.
//!
//! The app makes the words ([`FooterView`]) and their colors
//! ([`FooterLook`]). Each chip is a box with round corners, its words
//! in the terminal's family, upright, at the UI's size: the terminal's
//! line spacing, weight and slant do not reach it
//! ([`Renderer::footer_height`]). As it draws, it notes each chip's
//! box as a child of the strip, and [`Renderer::footer_hit`] walks
//! that tree.

mod layout;
mod state;

use crate::atlas::{Icon, ui_line_height};
use crate::renderer::Renderer;
use crate::ui::kit::{Canvas, cut_start_to_cells, cut_to_cells, has_room, measure};
use flux_types::{Color, FrameStrip, Point, Rect, Scene};

pub use flux_types::{Chip, ChipKind, FooterLook, FooterView};
use layout::{ChipPlace, Layout, Wants, strip_height};

pub(crate) use state::Footer;

/// A look for the strip's own tests: every color the same.
#[cfg(test)]
pub(crate) const fn tests_look() -> FooterLook {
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

    /// Draw the regions `scene` holds.
    ///
    /// Today that is the footer strip, the sidebar, the settings
    /// page, the palette, the changes columns, the notice, the
    /// dialog, the title bar, the find bar, the history panel, the
    /// sidebar card, the input bars, the completion menu, the panes
    /// and the frames round them. The footer is over the panes and
    /// their frames and under the sidebar. No strip, no sidebar, no
    /// page, or no palette, takes that region down. A column the
    /// scene does not name stays until it is taken down on its own,
    /// and so does a notice, and so does a dialog, and so does a
    /// title bar, and so does a find bar, and so does a history
    /// panel, and so does a sidebar card, and so do the input bars,
    /// and so does a completion menu, and so does a pane, and so do
    /// the frames.
    /// A footer rect with no width or height, or not a number,
    /// is a mistake: the strip is taken down, and it is logged when
    /// the rect comes to have no room, not again until it has had
    /// room. A region drawn as it was last time, on a screen that has
    /// not changed, is left as it is and nothing of it is sent again.
    pub fn draw(&mut self, scene: &Scene) {
        match &scene.footer {
            Some(strip) => self.paint_footer(&strip.view, strip.at, strip.look),
            None => self.take_footer_down(),
        }
        match &scene.sidebar {
            Some(panel) => self.paint_sidebar(panel),
            None => self.hide_sidebar(),
        }
        match &scene.page {
            Some(strip) => self.paint_page(strip),
            None => self.take_page_down(),
        }
        match &scene.overlay {
            Some(strip) => self.paint_overlay(Some(&strip.panel), strip.hover),
            None => self.paint_overlay(None, None),
        }
        for column in &scene.changes {
            self.set_surface_changes(column.id, Some(&column.view), column.rect, column.look);
        }
        if let Some(strip) = &scene.notice {
            self.set_notice(&strip.text, strip.tone);
        }
        if let Some(strip) = &scene.dialog {
            self.dialog.set_hover(strip.hover);
            self.set_dialog(Some(&strip.dialog));
        }
        if let Some(strip) = &scene.titlebar {
            self.set_titlebar(strip.height, strip.toggle_x);
        }
        if let Some(strip) = &scene.find {
            self.set_search_bar(&strip.query, strip.position, strip.total);
        }
        if let Some(panel) = &scene.history {
            self.set_history_panel(Some(panel));
        }
        if let Some(strip) = &scene.card {
            self.set_sidebar_card(Some(&strip.card), strip.left, strip.top);
        }
        if let Some(bars) = &scene.bars {
            self.set_input_bars(bars);
        }
        if let Some(strip) = &scene.completion {
            self.set_autocomplete_popup(strip);
        }
        for pane in &scene.panes {
            self.set_pane_grid(pane.id, &pane.grid, pane.view);
        }
        self.paint_frames(scene.frames.as_ref());
    }

    /// The lines round the panes. None leaves the ones up.
    fn paint_frames(&mut self, frames: Option<&FrameStrip>) {
        if let Some(strip) = frames {
            self.set_pane_frames(&strip.gutters, strip.focused, strip.room, strip.outer);
        }
    }

    /// Draw the strip in `rect` in `look`'s colors.
    fn paint_footer(&mut self, view: &FooterView, rect: Rect, look: FooterLook) {
        let room = has_room(rect);
        if self.footer.lost_room(room) {
            no_room(rect);
        }
        if !room {
            self.take_footer_down();
            return;
        }
        let screen = self.screen();
        if self.footer.is_of(view, look, rect, &screen) {
            return;
        }
        let (scale, size) = (self.ui_scale, text_size(self.ui_scale));
        let mut instances = std::mem::take(&mut self.footer.instances);
        instances.clear();
        let mut canvas = self.canvas(&screen.ui, &mut instances);
        // Monospace: one letter's width is every cell's.
        let cell = canvas.code_cell(size);
        let layout = Layout::new(rect, scale, cell, size);
        let chips = paint(&mut canvas, &layout, view, &look, screen.ground);
        self.footer.instances = instances;
        self.footer.keep(rect, chips, (view.clone(), look, screen));
        self.send_footer();
    }

    /// Take the strip down. A scene with no strip does this, and so
    /// does a strip whose rect has no room.
    fn take_footer_down(&mut self) {
        if self.footer.take_down() {
            self.send_footer();
        }
    }

    /// The chip under (`x`, `y`), as last drawn.
    ///
    /// The one in front, when two share the point. None outside the
    /// strip, or on the strip between the chips.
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
