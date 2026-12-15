//! Controls: the things a row offers to change a value. A toggle, a
//! stepper, a pick-from-list, a text field, a button, a color swatch.
//!
//! Any screen may use them. A control is drawn against a right edge,
//! centered in a row's height, and says where it ended up and which
//! of its parts can be pressed; what a press means is the caller's.
//! Sizes are in points.

use crate::atlas::{Icon, UiWeight, ui_line_height};
use flux_types::{Color, Rect};

use super::{Canvas, between, measure};

/// What a row offers to change its value.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Control {
    /// Nothing to change: a row that only says something.
    #[default]
    None,
    /// On or off.
    Toggle(bool),
    /// A number with a button either side to lower and raise it.
    Stepper(String),
    /// One of a list; a press moves to the next.
    Choice(String),
    /// Free text. `editing` shows a text cursor after it.
    Text {
        /// The text in the field.
        value: String,
        /// Whether it is being typed into.
        editing: bool,
    },
    /// Something to do, not a value.
    Button(String),
    /// A color: a swatch and its hex code, which can be typed over.
    Swatch {
        /// The color the swatch is filled with.
        color: Color,
        /// The text in the field beside it: the color's hex code, or
        /// what has been typed over it.
        hex: String,
        /// Whether `hex` is being typed over: shows a text cursor after it.
        editing: bool,
    },
}

/// A part of a control that can be pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ControlPart {
    /// The control itself: a toggle, a choice, a field, a button.
    Whole,
    /// A stepper's lower and raise buttons.
    Less,
    More,
}

/// Where a control was drawn.
pub(crate) struct Placed {
    /// Its left edge: what else is on the row must end before it.
    pub left: f32,
    /// What of it can be pressed, and where.
    pub parts: Vec<(Rect, ControlPart)>,
}

impl Canvas<'_> {
    /// Draw `control` with its right edge at `right`, centered in
    /// the height of `row`. `hover` is the part of it the pointer is
    /// over, if any. Says where it ended up and what of it can be
    /// pressed.
    pub(crate) fn control(
        &mut self,
        control: &Control,
        right: f32,
        row: Rect,
        hover: Option<ControlPart>,
    ) -> Placed {
        let mut parts: Vec<(Rect, ControlPart)> = Vec::new();
        let ui = self.ui;
        let ink = ui.input_text;
        let size = self.pt(measure::LABEL_PT);
        let h = self.pt(measure::CONTROL_HEIGHT).round();
        let top = row.y + ((row.height - h) * 0.5).round();
        let radius = self.pt(measure::RADIUS);
        let line = self.pt(measure::HAIRLINE);
        let text_top = |h: f32, top: f32| top + ((h - ui_line_height(size)) * 0.5).round();
        let over = |part: ControlPart| hover == Some(part);
        let field_bg = |hovered: bool| {
            if hovered {
                between(ui.popup_bg, ui.popup_selected_bg)
            } else {
                ui.popup_bg
            }
        };
        let left = match control {
            Control::None => right,
            Control::Toggle(on) => {
                let (w, th) = (
                    self.pt(measure::TOGGLE_WIDTH).round(),
                    self.pt(measure::TOGGLE_HEIGHT).round(),
                );
                let track = Rect::new(right - w, row.y + ((row.height - th) * 0.5).round(), w, th);
                let color = if *on { ui.accent } else { ui.divider };
                self.rounded(track, th, color);
                let inset = self.pt(measure::TOGGLE_INSET).round();
                let knob = th - inset * 2.0;
                let knob_x = if *on {
                    track.x + track.width - inset - knob
                } else {
                    track.x + inset
                };
                self.rounded(
                    Rect::new(knob_x, track.y + inset, knob, knob),
                    knob,
                    Color::new(1.0, 1.0, 1.0, 1.0),
                );
                parts.push((track, ControlPart::Whole));
                track.x
            }
            Control::Stepper(value) => {
                let button = self.pt(measure::STEPPER_BUTTON).round();
                let value_w = self.pt(measure::STEPPER_VALUE).round();
                let more = Rect::new(right - button, top, button, h);
                let less = Rect::new(more.x - value_w - button, top, button, h);
                for (rect, mark, part) in [
                    (less, "−", ControlPart::Less),
                    (more, "+", ControlPart::More),
                ] {
                    self.outlined(rect, radius, line, field_bg(over(part)), ui.divider);
                    let glyph = self.text(
                        mark,
                        self.pt(measure::STEPPER_MARK_PT),
                        UiWeight::Regular,
                        rect.width,
                    );
                    self.draw(
                        &glyph,
                        rect.x + ((rect.width - glyph.width) * 0.5).round(),
                        rect.y
                            + ((rect.height - ui_line_height(self.pt(measure::STEPPER_MARK_PT)))
                                * 0.5)
                                .round(),
                        ink,
                    );
                    parts.push((rect, part));
                }
                let text = self.text(value, size, UiWeight::Regular, value_w);
                self.draw(
                    &text,
                    less.x + button + ((value_w - text.width) * 0.5).round(),
                    text_top(h, top),
                    ink,
                );
                less.x
            }
            Control::Choice(value) => {
                let pad = self.pt(measure::CHOICE_PAD).round();
                let icon = self.pt(measure::CHEVRON).round();
                let text = self.text(
                    value,
                    size,
                    UiWeight::Regular,
                    self.pt(measure::FIELD_WIDTH),
                );
                let w = (text.width + pad * 3.0 + icon).round();
                let rect = Rect::new(right - w, top, w, h);
                self.outlined(
                    rect,
                    radius,
                    line,
                    field_bg(over(ControlPart::Whole)),
                    ui.divider,
                );
                self.draw(&text, rect.x + pad, text_top(h, top), ink);
                self.icon(
                    Icon::ChevronDown,
                    rect.x + rect.width - pad - icon,
                    rect.y + ((rect.height - icon) * 0.5).round(),
                    icon,
                    ui.input_dim,
                );
                parts.push((rect, ControlPart::Whole));
                rect.x
            }
            Control::Text { value, editing } => {
                let rect = Rect::new(
                    right - self.pt(measure::FIELD_WIDTH).round(),
                    top,
                    self.pt(measure::FIELD_WIDTH).round(),
                    h,
                );
                self.field(rect, value, *editing, over(ControlPart::Whole), None);
                parts.push((rect, ControlPart::Whole));
                rect.x
            }
            Control::Button(label) => {
                let pad = self.pt(measure::BUTTON_PAD).round();
                let text = self.text(
                    label,
                    size,
                    UiWeight::Regular,
                    self.pt(measure::FIELD_WIDTH),
                );
                let w = (text.width + pad * 2.0).round();
                let rect = Rect::new(right - w, top, w, h);
                self.outlined(
                    rect,
                    radius,
                    line,
                    field_bg(over(ControlPart::Whole)),
                    ui.divider,
                );
                self.draw(&text, rect.x + pad, text_top(h, top), ink);
                parts.push((rect, ControlPart::Whole));
                rect.x
            }
            Control::Swatch {
                color,
                hex,
                editing,
            } => {
                let w = self.pt(measure::HEX_FIELD_WIDTH).round();
                let rect = Rect::new(right - w, top, w, h);
                self.field(rect, hex, *editing, over(ControlPart::Whole), None);
                let swatch_side = self.pt(measure::SWATCH).round();
                let swatch = Rect::new(
                    rect.x - self.pt(measure::SWATCH_GAP).round() - swatch_side,
                    row.y + ((row.height - swatch_side) * 0.5).round(),
                    swatch_side,
                    swatch_side,
                );
                // The color itself, ringed so a swatch the color of
                // the page can still be seen.
                self.outlined(
                    swatch,
                    self.pt(measure::SWATCH_RADIUS),
                    line,
                    Color::new(color.r, color.g, color.b, 1.0),
                    ui.divider,
                );
                parts.push((rect, ControlPart::Whole));
                swatch.x
            }
        };
        Placed { left, parts }
    }

    /// A text field: a box, its text, and a text cursor after the
    /// text while it is being edited. Text too long for the field
    /// keeps its end in view.
    pub(crate) fn field(
        &mut self,
        rect: Rect,
        value: &str,
        editing: bool,
        hovered: bool,
        weight: Option<UiWeight>,
    ) {
        let ui = self.ui;
        let size = self.pt(measure::LABEL_PT);
        let pad = self.pt(measure::FIELD_PAD).round();
        let bg = if hovered && !editing {
            between(ui.popup_bg, ui.popup_selected_bg)
        } else {
            ui.popup_bg
        };
        let (border, line) = if editing {
            (ui.accent, self.pt(measure::FOCUS_RING))
        } else {
            (ui.divider, self.pt(measure::HAIRLINE))
        };
        self.outlined(rect, self.pt(measure::RADIUS), line, bg, border);
        let text = self.text_tail(
            value,
            size,
            weight.unwrap_or(UiWeight::Regular),
            (rect.width - pad * 2.0 - self.pt(measure::FIELD_CARET_ROOM)).max(0.0),
        );
        let top = rect.y + ((rect.height - ui_line_height(size)) * 0.5).round();
        self.draw(&text, rect.x + pad, top, ui.input_text);
        if editing {
            let caret_h = (size * 1.25).round();
            self.fill(
                Rect::new(
                    (rect.x + pad + text.width + self.pt(measure::CARET_GAP)).round(),
                    rect.y + ((rect.height - caret_h) * 0.5).round(),
                    self.pt(measure::CARET),
                    caret_h,
                ),
                ui.cursor,
            );
        }
    }
}
