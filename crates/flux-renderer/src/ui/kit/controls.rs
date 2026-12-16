//! Controls: the things a row offers to change a value. A toggle, a
//! stepper, a pick-from-list, a text field, a button, a color swatch.
//!
//! Any screen may use them. A control is drawn against a right edge,
//! centered in a row's height, and says where it ended up and which
//! of its parts can be pressed; what a press means is the caller's.
//! Sizes are in points.

use crate::atlas::{Icon, UiWeight};
use flux_types::{Color, Rect};

use super::{Band, Canvas, between, centered, measure};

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

/// Where a control goes: its right edge, the row it is centered in
/// the height of, and the part of it the pointer is over, if any.
#[derive(Clone, Copy)]
struct Slot {
    right: f32,
    row: Rect,
    hover: Option<ControlPart>,
}

impl Slot {
    fn over(&self, part: ControlPart) -> bool {
        self.hover == Some(part)
    }
}

impl Placed {
    /// A control that is one box, all of which can be pressed.
    fn whole(rect: Rect) -> Self {
        Self {
            left: rect.x,
            parts: vec![(rect, ControlPart::Whole)],
        }
    }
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
        let slot = Slot { right, row, hover };
        match control {
            Control::None => Placed {
                left: right,
                parts: Vec::new(),
            },
            Control::Toggle(on) => self.toggle(*on, slot),
            Control::Stepper(value) => self.stepper(value, slot),
            Control::Choice(value) => self.choice(value, slot),
            Control::Text { value, editing } => {
                let rect = self.control_box(slot, self.pt(measure::FIELD_WIDTH).round());
                self.field(rect, value, *editing, slot.over(ControlPart::Whole), None);
                Placed::whole(rect)
            }
            Control::Button(label) => self.button(label, slot),
            Control::Swatch {
                color,
                hex,
                editing,
            } => self.swatch(*color, (hex, *editing), slot),
        }
    }

    /// The box of a control `width` pixels wide in `slot`: the
    /// height every control but the toggle shares.
    fn control_box(&self, slot: Slot, width: f32) -> Rect {
        let height = self.pt(measure::CONTROL_HEIGHT).round();
        Rect::new(
            slot.right - width,
            Band::of(slot.row).center(height),
            width,
            height,
        )
    }

    /// The box of something that can be pressed: lighter while the
    /// pointer is over it.
    fn pressable(&mut self, rect: Rect, hovered: bool) {
        let ui = self.ui;
        let fill = if hovered {
            between(ui.popup_bg, ui.popup_selected_bg)
        } else {
            ui.popup_bg
        };
        self.outlined(
            rect,
            self.pt(measure::RADIUS),
            self.pt(measure::HAIRLINE),
            fill,
            ui.divider,
        );
    }

    /// On or off: a track in the accent color when on, its knob at
    /// the far end.
    fn toggle(&mut self, on: bool, slot: Slot) -> Placed {
        let ui = self.ui;
        let (w, th) = (
            self.pt(measure::TOGGLE_WIDTH).round(),
            self.pt(measure::TOGGLE_HEIGHT).round(),
        );
        let track = Rect::new(slot.right - w, Band::of(slot.row).center(th), w, th);
        let color = if on { ui.accent } else { ui.divider };
        self.rounded(track, th, color);
        let inset = self.pt(measure::TOGGLE_INSET).round();
        let knob = th - inset * 2.0;
        let knob_x = if on {
            track.x + track.width - inset - knob
        } else {
            track.x + inset
        };
        self.rounded(
            Rect::new(knob_x, track.y + inset, knob, knob),
            knob,
            Color::new(1.0, 1.0, 1.0, 1.0),
        );
        Placed::whole(track)
    }

    /// A number between a button to lower it and one to raise it.
    fn stepper(&mut self, value: &str, slot: Slot) -> Placed {
        let ink = self.ui.input_text;
        let size = self.pt(measure::LABEL_PT);
        let button = self.pt(measure::STEPPER_BUTTON).round();
        let value_w = self.pt(measure::STEPPER_VALUE).round();
        let more = self.control_box(slot, button);
        let less = Rect::new(more.x - value_w - button, more.y, button, more.height);
        let mut parts = Vec::new();
        for (rect, mark, part) in [
            (less, "−", ControlPart::Less),
            (more, "+", ControlPart::More),
        ] {
            self.pressable(rect, slot.over(part));
            let mark_size = self.pt(measure::STEPPER_MARK_PT);
            let glyph = self.text(mark, mark_size, UiWeight::Regular, rect.width);
            self.draw(
                &glyph,
                centered(rect.x, rect.width, glyph.width),
                Band::of(rect).text_top(mark_size),
                ink,
            );
            parts.push((rect, part));
        }
        let text = self.text(value, size, UiWeight::Regular, value_w);
        self.draw(
            &text,
            centered(less.x + button, value_w, text.width),
            Band::of(more).text_top(size),
            ink,
        );
        Placed {
            left: less.x,
            parts,
        }
    }

    /// One of a list: the one chosen, and a chevron.
    fn choice(&mut self, value: &str, slot: Slot) -> Placed {
        let ui = self.ui;
        let size = self.pt(measure::LABEL_PT);
        let pad = self.pt(measure::CHOICE_PAD).round();
        let icon = self.pt(measure::CHEVRON).round();
        let text = self.text(
            value,
            size,
            UiWeight::Regular,
            self.pt(measure::FIELD_WIDTH),
        );
        let rect = self.control_box(slot, (text.width + pad * 3.0 + icon).round());
        self.pressable(rect, slot.over(ControlPart::Whole));
        self.draw(
            &text,
            rect.x + pad,
            Band::of(rect).text_top(size),
            ui.input_text,
        );
        self.icon(
            Icon::ChevronDown,
            rect.x + rect.width - pad - icon,
            Band::of(rect).center(icon),
            icon,
            ui.input_dim,
        );
        Placed::whole(rect)
    }

    /// Something to do: its name in a box.
    fn button(&mut self, label: &str, slot: Slot) -> Placed {
        let size = self.pt(measure::LABEL_PT);
        let pad = self.pt(measure::BUTTON_PAD).round();
        let text = self.text(
            label,
            size,
            UiWeight::Regular,
            self.pt(measure::FIELD_WIDTH),
        );
        let rect = self.control_box(slot, (text.width + pad * 2.0).round());
        self.pressable(rect, slot.over(ControlPart::Whole));
        self.draw(
            &text,
            rect.x + pad,
            Band::of(rect).text_top(size),
            self.ui.input_text,
        );
        Placed::whole(rect)
    }

    /// A color: its swatch, and beside it the field `hex` (the text,
    /// and whether it is being typed over).
    fn swatch(&mut self, color: Color, hex: (&str, bool), slot: Slot) -> Placed {
        let (text, editing) = hex;
        let rect = self.control_box(slot, self.pt(measure::HEX_FIELD_WIDTH).round());
        self.field(rect, text, editing, slot.over(ControlPart::Whole), None);
        let side = self.pt(measure::SWATCH).round();
        let swatch = Rect::new(
            rect.x - self.pt(measure::SWATCH_GAP).round() - side,
            Band::of(slot.row).center(side),
            side,
            side,
        );
        // The color itself, ringed so a swatch the color of the page
        // can still be seen.
        self.outlined(
            swatch,
            self.pt(measure::SWATCH_RADIUS),
            self.pt(measure::HAIRLINE),
            Color::new(color.r, color.g, color.b, 1.0),
            self.ui.divider,
        );
        Placed {
            left: swatch.x,
            parts: vec![(rect, ControlPart::Whole)],
        }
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
        self.draw(
            &text,
            rect.x + pad,
            Band::of(rect).text_top(size),
            ui.input_text,
        );
        if editing {
            self.caret(rect.x + pad + text.width, Band::of(rect));
        }
    }
}
