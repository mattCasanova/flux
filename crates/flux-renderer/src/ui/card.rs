//! The card beside a sidebar entry: what its tab is doing, said in
//! full. A state chip, then a few lines each with an optional icon —
//! folder, branch, the program's own title, the last command, the
//! program in front. Shown while the pointer is on the entry.
//! Built from the kit: UI font, shapes, sizes in points.

use crate::atlas::{Icon, UiLine, UiWeight};
use crate::renderer::Renderer;
use crate::ui::kit::{Band, Canvas, measure};
use crate::ui::sidebar::{TabStatus, status_mark};
use flux_types::{Rect, num};

/// How much a line of the card stands out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardTone {
    /// The thing to read first: the title.
    Strong,
    /// A plain fact: the folder, the branch, the command.
    Plain,
    /// Small print: the program in front.
    Dim,
}

/// One line of the card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardLine {
    /// The icon before the text, if the line has one.
    pub icon: Option<Icon>,
    /// What the line says.
    pub text: String,
    /// How much the line stands out.
    pub tone: CardTone,
    /// When the text is too long, cut its start and keep its end: a
    /// folder's last names say more than its first.
    pub keep_end: bool,
}

/// The card for one sidebar entry, prepared by the app.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SidebarCard {
    /// The chip at the top: the tab's state and the words for it.
    /// `None` for a tab with nothing going on.
    pub state: Option<(TabStatus, String)>,
    /// The lines under the chip, top to bottom.
    pub lines: Vec<CardLine>,
}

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
}

impl Sizes {
    fn on(canvas: &Canvas<'_>) -> Self {
        let pt = |points: f32| canvas.pt(points).round();
        Self {
            pad: pt(measure::CARD_PAD),
            gap: pt(measure::CARD_GAP),
            row: pt(measure::CARD_ROW),
            icon: pt(measure::CARD_ICON),
            icon_gap: pt(measure::CARD_ICON_GAP),
            chip_h: pt(measure::CHIP_HEIGHT),
            chip_pad: pt(measure::CHIP_PAD),
            chip_dot: pt(measure::STATUS_DOT),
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

/// Draw `card` beside the point `at` (left, top) in a window of
/// size `window`, moved up if it would run off the bottom. Says
/// where it went; `None`, and nothing drawn, where there is no room
/// beside the panel.
fn draw_card(
    canvas: &mut Canvas<'_>,
    card: &SidebarCard,
    at: (f32, f32),
    window: (f32, f32),
) -> Option<Rect> {
    let sizes = Sizes::on(canvas);
    let Sizes { pad, gap, .. } = sizes;
    let left = (at.0 + gap).round();
    let most = canvas
        .pt(measure::CARD_MOST)
        .min(window.0 - left - gap)
        .round();
    let least = canvas.pt(measure::CARD_LEAST).round();
    let fits = most >= least;
    if !fits {
        return None;
    }
    let room = most - pad * 2.0;
    let indent = if card.lines.iter().any(|line| line.icon.is_some()) {
        sizes.icon + sizes.icon_gap
    } else {
        0.0
    };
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
    let top = at.1.min(window.1 - height - gap).max(gap).round();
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
        draw_line(canvas, line, (x, y), (indent, &sizes));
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

/// One line with its top left corner at `at`: its icon if it has
/// one, then its text `indent` pixels in.
fn draw_line(canvas: &mut Canvas<'_>, shaped: &Shaped<'_>, at: (f32, f32), layout: (f32, &Sizes)) {
    let ui = canvas.ui;
    let (x, y) = at;
    let (indent, sizes) = layout;
    let band = Band::new(y, sizes.row);
    let color = match shaped.line.tone {
        CardTone::Strong => ui.input_text,
        CardTone::Plain => ui.tab_text,
        CardTone::Dim => ui.input_dim,
    };
    if let Some(glyph) = shaped.line.icon {
        canvas.icon(glyph, x, band.center(sizes.icon), sizes.icon, color);
    }
    let text_y = band.text_top(shaped.size);
    let mut text_x = x + indent;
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
    pub fn set_sidebar_card(&mut self, card: Option<&SidebarCard>, left: f32, top: f32) {
        if card.is_none() && self.card_instances.is_empty() {
            return;
        }
        let mut instances = std::mem::take(&mut self.card_instances);
        instances.clear();
        self.card_rect = None;
        let window = (
            num::f32_from_u32(self.gpu.surface_config.width),
            num::f32_from_u32(self.gpu.surface_config.height),
        );
        if let Some(card) = card.filter(|card| card.state.is_some() || !card.lines.is_empty()) {
            let ui = self.ui.clone();
            let mut canvas = self.canvas(&ui, &mut instances);
            self.card_rect = draw_card(&mut canvas, card, (left, top), window);
        }
        self.card_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Where the card is on screen, if one is shown.
    pub const fn sidebar_card_rect(&self) -> Option<Rect> {
        self.card_rect
    }
}
