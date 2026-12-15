//! Controls: the things a row offers to change a value. A toggle, a
//! stepper, a pick-from-list, a text field, a button, a color swatch.
//!
//! Any screen may use them. A control is drawn against a right edge,
//! centered in a row's height, and says where it ended up and which
//! of its parts can be pressed; what a press means is the caller's.
//! Sizes are in points.

use crate::atlas::{Icon, UiWeight, ui_line_height};
use crate::core::CellInstance;
use crate::renderer::Renderer;
use crate::ui::kit::{self, measure};
use flux_types::{Color, Rect};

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
    Text { value: String, editing: bool },
    /// Something to do, not a value.
    Button(String),
    /// A color: a swatch and its hex code, which can be typed over.
    Swatch {
        color: Color,
        hex: String,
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

// Measures, in points.
const CONTROL_H: f32 = 26.0;
const TOGGLE_W: f32 = 40.0;
const TOGGLE_H: f32 = 22.0;
const STEP_BUTTON: f32 = 26.0;
const STEP_VALUE: f32 = 52.0;
const FIELD_W: f32 = 170.0;
const SWATCH: f32 = 22.0;
const HEX_W: f32 = 96.0;

impl Renderer {
    /// Draw `control` with its right edge at `right`, centered in
    /// the height of `row`. `hover` is the part of it the pointer is
    /// over, if any. Says where it ended up and what of it can be
    /// pressed.
    pub(crate) fn push_control(
        &mut self,
        control: &Control,
        right: f32,
        row: Rect,
        hover: Option<ControlPart>,
        instances: &mut Vec<CellInstance>,
    ) -> Placed {
        let mut parts: Vec<(Rect, ControlPart)> = Vec::new();
        let ui = self.ui.clone();
        let ink = ui.input_text;
        let size = self.pt(measure::LABEL_PT);
        let h = self.pt(CONTROL_H).round();
        let top = row.y + ((row.height - h) * 0.5).round();
        let radius = self.pt(measure::RADIUS);
        let line = self.pt(1.0);
        let text_top = |h: f32, top: f32| top + ((h - ui_line_height(size)) * 0.5).round();
        let over = |part: ControlPart| hover == Some(part);
        let field_bg = |hovered: bool| {
            if hovered {
                kit::between(ui.popup_bg, ui.popup_selected_bg)
            } else {
                ui.popup_bg
            }
        };
        let left = match control {
            Control::None => right,
            Control::Toggle(on) => {
                let (w, th) = (self.pt(TOGGLE_W).round(), self.pt(TOGGLE_H).round());
                let track = Rect::new(right - w, row.y + ((row.height - th) * 0.5).round(), w, th);
                let color = if *on { ui.accent } else { ui.divider };
                instances.push(kit::rounded(track, th, color));
                let inset = self.pt(3.0).round();
                let knob = th - inset * 2.0;
                let knob_x = if *on {
                    track.x + track.width - inset - knob
                } else {
                    track.x + inset
                };
                instances.push(kit::rounded(
                    Rect::new(knob_x, track.y + inset, knob, knob),
                    knob,
                    Color::new(1.0, 1.0, 1.0, 1.0),
                ));
                parts.push((track, ControlPart::Whole));
                track.x
            }
            Control::Stepper(value) => {
                let button = self.pt(STEP_BUTTON).round();
                let value_w = self.pt(STEP_VALUE).round();
                let more = Rect::new(right - button, top, button, h);
                let less = Rect::new(more.x - value_w - button, top, button, h);
                for (rect, mark, part) in [
                    (less, "−", ControlPart::Less),
                    (more, "+", ControlPart::More),
                ] {
                    instances.push(kit::outlined(
                        rect,
                        radius,
                        line,
                        field_bg(over(part)),
                        ui.divider,
                    ));
                    let glyph = self.fit_ui(mark, self.pt(15.0), UiWeight::Regular, rect.width);
                    self.push_ui_line(
                        &glyph,
                        rect.x + ((rect.width - glyph.width) * 0.5).round(),
                        rect.y + ((rect.height - ui_line_height(self.pt(15.0))) * 0.5).round(),
                        ink,
                        instances,
                    );
                    parts.push((rect, part));
                }
                let text = self.fit_ui(value, size, UiWeight::Regular, value_w);
                self.push_ui_line(
                    &text,
                    less.x + button + ((value_w - text.width) * 0.5).round(),
                    text_top(h, top),
                    ink,
                    instances,
                );
                less.x
            }
            Control::Choice(value) => {
                let pad = self.pt(10.0).round();
                let icon = self.pt(14.0).round();
                let text = self.fit_ui(value, size, UiWeight::Regular, self.pt(FIELD_W));
                let w = (text.width + pad * 3.0 + icon).round();
                let rect = Rect::new(right - w, top, w, h);
                instances.push(kit::outlined(
                    rect,
                    radius,
                    line,
                    field_bg(over(ControlPart::Whole)),
                    ui.divider,
                ));
                self.push_ui_line(&text, rect.x + pad, text_top(h, top), ink, instances);
                self.push_icon(
                    Icon::ChevronDown,
                    rect.x + rect.width - pad - icon,
                    rect.y + ((rect.height - icon) * 0.5).round(),
                    icon,
                    ui.input_dim,
                    instances,
                );
                parts.push((rect, ControlPart::Whole));
                rect.x
            }
            Control::Text { value, editing } => {
                let rect = Rect::new(
                    right - self.pt(FIELD_W).round(),
                    top,
                    self.pt(FIELD_W).round(),
                    h,
                );
                self.push_field(
                    rect,
                    value,
                    *editing,
                    over(ControlPart::Whole),
                    None,
                    instances,
                );
                parts.push((rect, ControlPart::Whole));
                rect.x
            }
            Control::Button(label) => {
                let pad = self.pt(14.0).round();
                let text = self.fit_ui(label, size, UiWeight::Regular, self.pt(FIELD_W));
                let w = (text.width + pad * 2.0).round();
                let rect = Rect::new(right - w, top, w, h);
                instances.push(kit::outlined(
                    rect,
                    radius,
                    line,
                    field_bg(over(ControlPart::Whole)),
                    ui.divider,
                ));
                self.push_ui_line(&text, rect.x + pad, text_top(h, top), ink, instances);
                parts.push((rect, ControlPart::Whole));
                rect.x
            }
            Control::Swatch {
                color,
                hex,
                editing,
            } => {
                let w = self.pt(HEX_W).round();
                let rect = Rect::new(right - w, top, w, h);
                self.push_field(
                    rect,
                    hex,
                    *editing,
                    over(ControlPart::Whole),
                    None,
                    instances,
                );
                let side = self.pt(SWATCH).round();
                let swatch = Rect::new(
                    rect.x - self.pt(10.0).round() - side,
                    row.y + ((row.height - side) * 0.5).round(),
                    side,
                    side,
                );
                // The color itself, ringed so a swatch the color of
                // the page can still be seen.
                instances.push(kit::outlined(
                    swatch,
                    self.pt(5.0),
                    line,
                    Color::new(color.r, color.g, color.b, 1.0),
                    ui.divider,
                ));
                parts.push((rect, ControlPart::Whole));
                swatch.x
            }
        };
        Placed { left, parts }
    }

    /// A text field: a box, its text, and a text cursor after the
    /// text while it is being edited. Text too long for the field
    /// keeps its end in view.
    pub(crate) fn push_field(
        &mut self,
        rect: Rect,
        value: &str,
        editing: bool,
        hovered: bool,
        weight: Option<UiWeight>,
        instances: &mut Vec<CellInstance>,
    ) {
        let ui = self.ui.clone();
        let size = self.pt(measure::LABEL_PT);
        let pad = self.pt(9.0).round();
        let bg = if hovered && !editing {
            kit::between(ui.popup_bg, ui.popup_selected_bg)
        } else {
            ui.popup_bg
        };
        let (border, line) = if editing {
            (ui.accent, self.pt(1.5))
        } else {
            (ui.divider, self.pt(1.0))
        };
        instances.push(kit::outlined(
            rect,
            self.pt(measure::RADIUS),
            line,
            bg,
            border,
        ));
        let text = self.fit_ui_tail(
            value,
            size,
            weight.unwrap_or(UiWeight::Regular),
            (rect.width - pad * 2.0 - self.pt(3.0)).max(0.0),
        );
        let top = rect.y + ((rect.height - ui_line_height(size)) * 0.5).round();
        self.push_ui_line(&text, rect.x + pad, top, ui.input_text, instances);
        if editing {
            let caret_h = (size * 1.25).round();
            instances.push(kit::fill(
                Rect::new(
                    (rect.x + pad + text.width + self.pt(1.0)).round(),
                    rect.y + ((rect.height - caret_h) * 0.5).round(),
                    self.pt(1.5),
                    caret_h,
                ),
                ui.cursor,
            ));
        }
    }
}
