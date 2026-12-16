//! Key hints: a line saying what some keys do, each key drawn as a
//! key cap with the words after it.

use crate::atlas::{UiLine, UiWeight};
use flux_types::Rect;

use super::{Band, Canvas, centered, measure};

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
            height: canvas.pt(measure::KEYCAP_HEIGHT).round(),
            pad: canvas.pt(measure::KEYCAP_PAD).round(),
            gap: canvas.pt(measure::KEYCAP_GAP).round(),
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
    /// Draw `hints` one after another in `band`, from `span.0`. A
    /// hint is drawn whole or not at all: the first that would run
    /// past `span.1` ends the line. `room` is the most pixels any one
    /// key or run of words is given.
    pub(crate) fn key_hints(&mut self, hints: &[KeyHint], band: Band, span: (f32, f32), room: f32) {
        let cap = Cap::on(self);
        let hint_gap = self.pt(measure::HISTORY_HINT_GAP).round();
        let (mut x, right) = span;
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
                x += self.keycap(key, x, band, &cap);
            }
            self.draw(&does, x, band.text_top(cap.text), self.ui.input_dim);
            x += does.width + hint_gap;
        }
    }

    /// Draw one key cap with its left edge at `x`, in the middle of
    /// `band`. Says how far the next thing is from `x`.
    fn keycap(&mut self, key: &UiLine, x: f32, band: Band, cap: &Cap) -> f32 {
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
