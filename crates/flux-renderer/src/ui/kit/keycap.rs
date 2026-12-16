//! Key hints: a line saying what some keys do, each key drawn as a
//! key cap with the words after it.

use crate::atlas::{UiLine, UiWeight};
use flux_types::Rect;

use super::{Band, Canvas, Span, centered, measure};

/// What some keys do: the keys, each drawn as a key cap, and the
/// words after them ("to navigate").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyHint {
    /// The keys, each drawn as its own key cap.
    pub keys: Vec<String>,
    /// The words after the keys: what they do ("to navigate").
    pub does: String,
}

/// A key cap's sizes on this screen, in pixels.
struct Cap {
    height: f32,
    pad: f32,
    gap: f32,
    /// The size of the text on it, and of the words beside it.
    text: f32,
}

impl Cap {
    fn on(canvas: &Canvas<'_>) -> Self {
        Self {
            height: canvas.px(measure::KEYCAP_HEIGHT),
            pad: canvas.px(measure::KEYCAP_PAD),
            gap: canvas.px(measure::KEYCAP_GAP),
            text: canvas.pt(measure::DETAIL_PT),
        }
    }

    /// How wide the cap of a key whose text is `key` pixels wide is:
    /// no narrower than it is tall.
    fn width(&self, key: f32) -> f32 {
        key.max(self.height - self.pad * 2.0) + self.pad * 2.0
    }
}

impl Canvas<'_> {
    /// Draw `hints` one after another in `band`, from the start of
    /// `span`. A hint is drawn whole or not at all: the first that
    /// would run past its end ends the line. `room` is the most
    /// pixels any one key or run of words is given.
    pub(crate) fn key_hints(&mut self, hints: &[KeyHint], band: Band, span: Span, room: f32) {
        let cap = Cap::on(self);
        let hint_gap = self.px(measure::HISTORY_HINT_GAP);
        let Span {
            from: mut x,
            to: right,
        } = span;
        for hint in hints {
            let keys: Vec<_> = hint
                .keys
                .iter()
                .map(|key| self.text(key, cap.text, UiWeight::Regular, room))
                .collect();
            let does = self.text(&hint.does, cap.text, UiWeight::Regular, room);
            let wide: f32 = keys
                .iter()
                .map(|key| cap.width(key.width) + cap.gap)
                .sum::<f32>()
                + does.width;
            if x + wide > right {
                break;
            }
            for key in &keys {
                x += self.keycap_and_advance(key, x, band, &cap);
            }
            self.draw(&does, x, band.text_top(cap.text), self.ui.input_dim);
            x += does.width + hint_gap;
        }
    }

    /// Draw one key cap with its left edge at `x`, in the middle of
    /// `band`. Says how far the next thing is from `x`.
    fn keycap_and_advance(&mut self, key: &UiLine, x: f32, band: Band, cap: &Cap) -> f32 {
        let width = cap.width(key.width).round();
        let face = Rect::new(x, band.center(cap.height), width, cap.height);
        self.rounded(
            face,
            self.pt(measure::KEYCAP_RADIUS),
            self.ui.tab_focused_bg,
        );
        self.draw(
            key,
            centered(x, width, key.width),
            Band::of(face).text_top(cap.text),
            self.ui.tab_text,
        );
        width + cap.gap
    }
}
