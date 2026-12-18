//! The card beside a sidebar entry: what its tab is doing, said in
//! full. A state chip, then a few lines each with an optional icon —
//! folder, branch, the program's own title, the last command, the
//! program in front. Shown while the pointer is on the entry.
//! Built from the kit: UI font, shapes, sizes in points.

use crate::atlas::{UiLine, UiWeight};
use crate::renderer::Renderer;
use crate::ui::kit::{Band, Canvas, measure};
use crate::ui::sidebar::{TabStatus, status_mark};
use flux_types::{Node, Point, Rect, num};

mod place;

pub use flux_types::{CardLine, CardTone, SidebarCard};
pub(crate) use place::Place;

use place::Asked;

/// The card's sizes on this screen, in pixels.
struct Sizes {
    /// The space inside the card's edge, and the gap between it and
    /// the panel (and between its chip and its lines).
    pad: f32,
    gap: f32,
    /// The height of a line, its icon, and the gap after the icon.
    row: f32,
    icon: f32,
    icon_gap: f32,
    /// The state chip: its height, the space inside each end, and
    /// its dot.
    chip_h: f32,
    chip_pad: f32,
    chip_dot: f32,
    /// The two sizes of text.
    label: f32,
    detail: f32,
    /// How far in a line's text starts: room for an icon, if any
    /// line of the card has one.
    indent: f32,
}

impl Sizes {
    /// The sizes `card` is drawn at.
    fn of(canvas: &Canvas<'_>, card: &SidebarCard) -> Self {
        let icon = canvas.px(measure::CARD_ICON);
        let icon_gap = canvas.px(measure::CARD_ICON_GAP);
        let indent = if card.lines.iter().any(|line| line.icon.is_some()) {
            icon + icon_gap
        } else {
            0.0
        };
        Self {
            indent,
            pad: canvas.px(measure::CARD_PAD),
            gap: canvas.px(measure::CARD_GAP),
            row: canvas.px(measure::CARD_ROW),
            icon,
            icon_gap,
            chip_h: canvas.px(measure::CHIP_HEIGHT),
            chip_pad: canvas.px(measure::CHIP_PAD),
            chip_dot: canvas.px(measure::STATUS_DOT),
            label: canvas.pt(measure::LABEL_PT),
            detail: canvas.pt(measure::DETAIL_PT),
        }
    }
}

/// One line of the card, shaped: the card is as wide as its longest.
struct Shaped<'c> {
    line: &'c CardLine,
    /// The size of its text.
    size: f32,
    /// The mark where a line that keeps its end was cut: at its start.
    lead: Option<UiLine>,
    text: UiLine,
}

/// Shape `line` to fit `room` pixels.
fn shape_line<'c>(
    canvas: &mut Canvas<'_>,
    line: &'c CardLine,
    sizes: &Sizes,
    room: f32,
) -> Shaped<'c> {
    let (size, weight) = match line.tone {
        CardTone::Strong => (sizes.label, UiWeight::Semibold),
        CardTone::Plain => (sizes.label, UiWeight::Regular),
        CardTone::Dim => (sizes.detail, UiWeight::Regular),
    };
    // A mark where the cut is: at the start for a line that keeps
    // its end.
    let mark = canvas.text("…", size, weight, room);
    let too_long = line.keep_end && canvas.text(&line.text, size, weight, f32::MAX).width > room;
    let (lead, text) = if too_long {
        let tail = canvas.text_tail(&line.text, size, weight, room - mark.width);
        (Some(mark), tail)
    } else {
        (None, canvas.text(&line.text, size, weight, room))
    };
    Shaped {
        line,
        size,
        lead,
        text,
    }
}

/// Draw `card` beside the point (`left`, `top`) in `window`, moved
/// up if it would run off the bottom. Says where it went; `None`,
/// and nothing drawn, where there is no room beside the panel.
fn draw_card(
    canvas: &mut Canvas<'_>,
    card: &SidebarCard,
    left: f32,
    top: f32,
    window: Rect,
) -> Option<Rect> {
    let sizes = Sizes::of(canvas, card);
    let Sizes {
        pad, gap, indent, ..
    } = sizes;
    let left = (left + gap).round();
    let most = canvas
        .pt(measure::CARD_MOST)
        .min(window.width - left - gap)
        .round();
    let least = canvas.px(measure::CARD_LEAST);
    let fits = most >= least;
    if !fits {
        return None;
    }
    let room = most - pad * 2.0;
    // Shape first: the card is as wide as its longest line.
    let chip = card.state.as_ref().map(|(status, words)| {
        let chip_room = room - sizes.chip_pad * 2.0 - sizes.chip_dot - sizes.icon_gap;
        let line = canvas.text(words, sizes.detail, UiWeight::Semibold, chip_room);
        (*status, line)
    });
    let lines: Vec<_> = card
        .lines
        .iter()
        .map(|line| shape_line(canvas, line, &sizes, room - indent))
        .collect();
    let chip_w = chip.as_ref().map_or(0.0, |(_, line)| {
        line.width + sizes.chip_pad * 2.0 + sizes.chip_dot + sizes.icon_gap
    });
    let widest = lines
        .iter()
        .map(|line| line.text.width + indent + line.lead.as_ref().map_or(0.0, |mark| mark.width))
        .fold(chip_w, f32::max);
    let width = (widest + pad * 2.0).round().clamp(least, most);
    let chip_rows = if chip.is_some() {
        sizes.chip_h + gap
    } else {
        0.0
    };
    let height = pad * 2.0 + chip_rows + sizes.row * num::f32_from_usize(lines.len());
    let top = top.min(window.height - height - gap).max(gap).round();
    let rect = Rect::new(left, top, width, height);
    canvas.panel(rect);

    let x = left + pad;
    let mut y = top + pad;
    if let Some((status, line)) = chip {
        let pill = Rect::new(x, y, chip_w.round(), sizes.chip_h);
        draw_chip(canvas, pill, status, &line, &sizes);
        y += sizes.chip_h + gap;
    }
    for line in &lines {
        draw_line(canvas, line, x, y, &sizes);
        y += sizes.row;
    }
    Some(rect)
}

/// The state chip: a pill with the status dot and the words for it.
fn draw_chip(
    canvas: &mut Canvas<'_>,
    pill: Rect,
    status: TabStatus,
    words: &UiLine,
    sizes: &Sizes,
) {
    let ui = canvas.ui;
    let band = Band::of(pill);
    canvas.rounded(pill, sizes.chip_h * 0.5, ui.popup_selected_bg);
    if let Some((color, hollow)) = status_mark(ui, status) {
        let dot = Rect::new(
            pill.x + sizes.chip_pad,
            band.center(sizes.chip_dot),
            sizes.chip_dot,
            sizes.chip_dot,
        );
        canvas.dot(dot, color, hollow);
    }
    canvas.draw(
        words,
        pill.x + sizes.chip_pad + sizes.chip_dot + sizes.icon_gap,
        band.text_top(sizes.detail),
        ui.popup_selected_text,
    );
}

/// One line with its top left corner at (`x`, `y`): its icon if it
/// has one, then its text, set in by the card's indent.
fn draw_line(canvas: &mut Canvas<'_>, shaped: &Shaped<'_>, x: f32, y: f32, sizes: &Sizes) {
    let ui = canvas.ui;
    let band = Band::new(y, sizes.row);
    let color = match shaped.line.tone {
        CardTone::Strong => ui.input_text,
        CardTone::Plain => ui.tab_text,
        CardTone::Dim => ui.input_dim,
    };
    if let Some(glyph) = shaped.line.icon {
        let at = Point::new(x, band.center(sizes.icon));
        canvas.icon(glyph, at, sizes.icon, color);
    }
    let text_y = band.text_top(shaped.size);
    let mut text_x = x + sizes.indent;
    if let Some(mark) = &shaped.lead {
        canvas.draw(mark, text_x, text_y, color);
        text_x += mark.width;
    }
    canvas.draw(&shaped.text, text_x, text_y, color);
}

impl Renderer {
    /// Show `card` with its top left corner at (`left`, `top`) pixels:
    /// beside the panel, level with its entry. It is as wide as its
    /// longest line needs, up to a limit, and moves up if it would
    /// run off the bottom of the window. `None` takes it down.
    ///
    /// The same card, in the same place, on the same screen, is left
    /// as it is.
    pub fn set_sidebar_card(&mut self, card: Option<&SidebarCard>, left: f32, top: f32) {
        let Some(card) = card else {
            self.hide_card();
            return;
        };
        let screen = self.screen();
        let drawn = {
            let ask = Asked {
                card,
                left,
                top,
                window: (
                    self.gpu.surface_config.width,
                    self.gpu.surface_config.height,
                ),
                screen: &screen,
            };
            if self.card.same(&ask) {
                return;
            }
            self.paint_card(&ask);
            (
                ask.card.clone(),
                (ask.left.to_bits(), ask.top.to_bits()),
                ask.window,
            )
        };
        self.card.keep(drawn.0, drawn.1, drawn.2, screen);
    }

    /// Draw `ask`'s card and remember where it went.
    fn paint_card(&mut self, ask: &Asked<'_>) {
        let mut instances = std::mem::take(&mut self.card.instances);
        instances.clear();
        self.card.rect = None;
        let window = Rect::new(
            0.0,
            0.0,
            num::f32_from_u32(ask.window.0),
            num::f32_from_u32(ask.window.1),
        );
        if ask.card.state.is_some() || !ask.card.lines.is_empty() {
            let ui = self.ui.clone();
            let mut canvas = self.canvas(&ui, &mut instances);
            self.card.rect = draw_card(&mut canvas, ask.card, ask.left, ask.top, window);
        }
        self.card.instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Take the card down. One that is already down is left, and
    /// nothing is sent.
    fn hide_card(&mut self) {
        if self.card.instances.is_empty() {
            self.card.stale();
            return;
        }
        self.card.take_down();
        self.rebuild_combined_buffer();
    }

    /// Where the card is on screen, if one is shown.
    pub const fn sidebar_card_rect(&self) -> Option<Rect> {
        self.card.rect
    }

    /// Whether (`x`, `y`), in pixels, is on the sidebar card.
    ///
    /// The card is one view. Its left and top edges count, and its
    /// right and bottom edges do not. Nothing is there when the card
    /// is not up. A press is not taken here: the card only says what
    /// the entry is doing, and a click still reaches whatever is
    /// under it.
    #[must_use]
    pub fn sidebar_card_hit(&self, x: f32, y: f32) -> bool {
        self.card
            .rect
            .is_some_and(|card| card_tree(card).hit(x, y).is_some())
    }
}

/// The sidebar card as one view.
const fn card_tree(card: Rect) -> Node<()> {
    Node::new(card, Some(()))
}

#[cfg(test)]
mod tests {
    use super::card_tree;
    use flux_types::Rect;

    /// The card answers inside its edges. The left and top count.
    /// The right and bottom do not. It has no child in front of it.
    #[test]
    fn the_card_answers_inside_its_edges() {
        let card = Rect::new(240.0, 80.0, 160.0, 90.0);
        let tree = card_tree(card);
        let points = [
            (240.0, 80.0),
            (399.0, 169.0),
            (400.0, 120.0),
            (300.0, 170.0),
            (239.0, 100.0),
        ];
        let mut inside = Vec::new();
        for (x, y) in points {
            inside.push(tree.hit(x, y).is_some());
        }
        assert_eq!(inside, [true, true, false, false, false]);
    }
}
