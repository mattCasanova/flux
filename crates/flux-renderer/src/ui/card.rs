//! The card beside a sidebar entry: what its tab is doing, said in
//! full. A state chip, then a few lines each with an optional icon —
//! folder, branch, the program's own title, the last command, the
//! program in front. Shown while the pointer is on the entry.
//! Built from the kit: UI font, shapes, sizes in points.

use crate::atlas::{Icon, UiWeight, ui_line_height};
use crate::renderer::Renderer;
use crate::ui::kit::{Canvas, measure};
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
        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        if let Some(card) = card.filter(|card| card.state.is_some() || !card.lines.is_empty()) {
            let ui = self.ui.clone();
            let mut canvas = Canvas::new(
                &mut self.atlas,
                &self.gpu.queue,
                self.ui_scale,
                &ui,
                &mut instances,
            );
            let pad = canvas.pt(measure::CARD_PAD).round();
            let gap = canvas.pt(measure::CARD_GAP).round();
            let row = canvas.pt(measure::CARD_ROW).round();
            let icon = canvas.pt(measure::CARD_ICON).round();
            let icon_gap = canvas.pt(measure::CARD_ICON_GAP).round();
            let chip_h = canvas.pt(measure::CHIP_HEIGHT).round();
            let chip_pad = canvas.pt(measure::CHIP_PAD).round();
            let chip_dot = canvas.pt(measure::STATUS_DOT).round();
            let label = canvas.pt(measure::LABEL_PT);
            let detail = canvas.pt(measure::DETAIL_PT);
            let left = (left + gap).round();
            let most = canvas
                .pt(measure::CARD_MOST)
                .min(window_w - left - gap)
                .round();
            let least = canvas.pt(measure::CARD_LEAST).round();
            // No room beside the panel: no card.
            if most >= least {
                let room = most - pad * 2.0;
                let indent = if card.lines.iter().any(|line| line.icon.is_some()) {
                    icon + icon_gap
                } else {
                    0.0
                };
                // Shape first: the card is as wide as its longest line.
                let chip = card.state.as_ref().map(|(status, words)| {
                    let line = canvas.text(
                        words,
                        detail,
                        UiWeight::Semibold,
                        room - chip_pad * 2.0 - chip_dot - icon_gap,
                    );
                    (*status, line)
                });
                let lines: Vec<_> = card
                    .lines
                    .iter()
                    .map(|line| {
                        let (size, weight) = match line.tone {
                            CardTone::Strong => (label, UiWeight::Semibold),
                            CardTone::Plain => (label, UiWeight::Regular),
                            CardTone::Dim => (detail, UiWeight::Regular),
                        };
                        let room = room - indent;
                        // A mark where the cut is: at the start for a
                        // line that keeps its end.
                        let mark = canvas.text("…", size, weight, room);
                        let too_long = line.keep_end
                            && canvas.text(&line.text, size, weight, f32::MAX).width > room;
                        let (lead, shaped) = if too_long {
                            let tail =
                                canvas.text_tail(&line.text, size, weight, room - mark.width);
                            (Some(mark), tail)
                        } else {
                            (None, canvas.text(&line.text, size, weight, room))
                        };
                        (line, size, lead, shaped)
                    })
                    .collect();
                let chip_w = chip.as_ref().map_or(0.0, |(_, line)| {
                    line.width + chip_pad * 2.0 + chip_dot + icon_gap
                });
                let widest = lines
                    .iter()
                    .map(|(_, _, lead, shaped)| {
                        shaped.width + indent + lead.as_ref().map_or(0.0, |mark| mark.width)
                    })
                    .fold(chip_w, f32::max);
                let width = (widest + pad * 2.0).round().clamp(least, most);
                let chip_rows = if chip.is_some() { chip_h + gap } else { 0.0 };
                let height = pad * 2.0 + chip_rows + row * num::f32_from_usize(lines.len());
                let top = top.min(window_h - height - gap).max(gap).round();
                let rect = Rect::new(left, top, width, height);
                canvas.panel(rect);

                let x = left + pad;
                let mut y = top + pad;
                if let Some((status, line)) = chip {
                    let pill = Rect::new(x, y, chip_w.round(), chip_h);
                    canvas.rounded(pill, chip_h * 0.5, ui.popup_selected_bg);
                    if let Some((color, hollow)) = status_mark(&ui, status) {
                        let dot = Rect::new(
                            x + chip_pad,
                            y + ((chip_h - chip_dot) * 0.5).round(),
                            chip_dot,
                            chip_dot,
                        );
                        canvas.dot(dot, color, hollow);
                    }
                    canvas.draw(
                        &line,
                        x + chip_pad + chip_dot + icon_gap,
                        y + ((chip_h - ui_line_height(detail)) * 0.5).round(),
                        ui.popup_selected_text,
                    );
                    y += chip_h + gap;
                }
                for (line, size, lead, shaped) in lines {
                    let color = match line.tone {
                        CardTone::Strong => ui.input_text,
                        CardTone::Plain => ui.tab_text,
                        CardTone::Dim => ui.input_dim,
                    };
                    if let Some(glyph) = line.icon {
                        canvas.icon(glyph, x, y + ((row - icon) * 0.5).round(), icon, color);
                    }
                    let text_y = y + ((row - ui_line_height(size)) * 0.5).round();
                    let mut text_x = x + indent;
                    if let Some(mark) = lead {
                        canvas.draw(&mark, text_x, text_y, color);
                        text_x += mark.width;
                    }
                    canvas.draw(&shaped, text_x, text_y, color);
                    y += row;
                }
                self.card_rect = Some(rect);
            }
        }
        self.card_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Where the card is on screen, if one is shown.
    pub const fn sidebar_card_rect(&self) -> Option<Rect> {
        self.card_rect
    }
}
