//! Controls: the things a row offers to change a value. A toggle, a
//! stepper, a pick-from-list, a text field, a button, a color swatch.
//!
//! Any screen may use them. A control is drawn against a right edge,
//! centered in a row's height, and says where it ended up and which
//! of its parts can be pressed; what a press means is the caller's.
//! Sizes are in points.

use crate::atlas::{Icon, UiWeight};
use flux_types::{Color, Point, Rect};

use super::{Band, Canvas, Outline, between, centered, measure};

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
    /// A stepper whose number is being typed over: a field between
    /// its buttons. `selected` marks all of `value`, which the next
    /// key typed replaces.
    StepperTyping {
        /// The text in the field.
        value: String,
        /// Whether all of it is selected.
        selected: bool,
    },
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
            Control::Stepper(value) => self.stepper(value, None, slot),
            Control::StepperTyping { value, selected } => {
                self.stepper(value, Some(*selected), slot)
            }
            Control::Choice(value) => self.choice(value, slot),
            Control::Text { value, editing } => {
                let rect = self.control_box(slot, self.px(measure::FIELD_WIDTH));
                self.field(rect, value, *editing, slot.over(ControlPart::Whole));
                Placed::whole(rect)
            }
            Control::Button(label) => self.button(label, slot),
            Control::Swatch {
                color,
                hex,
                editing,
            } => self.swatch(*color, hex, *editing, slot),
        }
    }

    /// The box of a control `width` pixels wide in `slot`: the
    /// height every control but the toggle shares.
    fn control_box(&self, slot: Slot, width: f32) -> Rect {
        let height = self.px(measure::CONTROL_HEIGHT);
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
        let edge = self.thin_outline(ui.divider);
        self.outlined(rect, self.pt(measure::RADIUS), fill, edge);
    }

    /// On or off: a track in the accent color when on, its knob at
    /// the far end.
    fn toggle(&mut self, on: bool, slot: Slot) -> Placed {
        let ui = self.ui;
        let (w, th) = (
            self.px(measure::TOGGLE_WIDTH),
            self.px(measure::TOGGLE_HEIGHT),
        );
        let track = Rect::new(slot.right - w, Band::of(slot.row).center(th), w, th);
        let color = if on { ui.accent } else { ui.divider };
        self.rounded(track, th, color);
        let inset = self.px(measure::TOGGLE_INSET);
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
    /// The number can be pressed too. `typing` makes it a field
    /// being typed in, with all of its text selected or not.
    fn stepper(&mut self, value: &str, typing: Option<bool>, slot: Slot) -> Placed {
        let ink = self.ui.input_text;
        let size = self.pt(measure::LABEL_PT);
        let button = self.px(measure::STEPPER_BUTTON);
        let value_w = self.px(measure::STEPPER_VALUE);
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
        let number = Rect::new(less.x + button, more.y, value_w, more.height);
        if let Some(selected) = typing {
            self.field_box(number, true, false);
            let width = self.field_text(number, value, selected);
            if !selected {
                self.caret(
                    number.x + self.px(measure::FIELD_PAD) + width,
                    Band::of(number),
                );
            }
        } else {
            let text = self.text(value, size, UiWeight::Regular, value_w);
            self.draw(
                &text,
                centered(number.x, value_w, text.width),
                Band::of(more).text_top(size),
                ink,
            );
        }
        parts.push((number, ControlPart::Whole));
        Placed {
            left: less.x,
            parts,
        }
    }

    /// One of a list: the one chosen, and a chevron.
    fn choice(&mut self, value: &str, slot: Slot) -> Placed {
        let pad = self.px(measure::CHOICE_PAD);
        let icon = self.px(measure::CHEVRON);
        let rect = self.named_box(value, slot, pad, |text| text + pad * 3.0 + icon);
        let at = Point::new(
            rect.x + rect.width - pad - icon,
            Band::of(rect).center(icon),
        );
        self.icon(Icon::ChevronDown, at, icon, self.ui.input_dim);
        Placed::whole(rect)
    }

    /// Something to do: its name in a box.
    fn button(&mut self, label: &str, slot: Slot) -> Placed {
        let pad = self.px(measure::BUTTON_PAD);
        let rect = self.named_box(label, slot, pad, |text| text + pad * 2.0);
        Placed::whole(rect)
    }

    /// A box to press with `name` in it, `pad` pixels in from its
    /// left edge. `width` is handed the name's width and gives the
    /// box's. Returns the box.
    fn named_box(
        &mut self,
        name: &str,
        slot: Slot,
        pad: f32,
        width: impl FnOnce(f32) -> f32,
    ) -> Rect {
        let size = self.pt(measure::LABEL_PT);
        let text = self.text(name, size, UiWeight::Regular, self.pt(measure::FIELD_WIDTH));
        let rect = self.control_box(slot, width(text.width).round());
        self.pressable(rect, slot.over(ControlPart::Whole));
        self.draw(
            &text,
            rect.x + pad,
            Band::of(rect).text_top(size),
            self.ui.input_text,
        );
        rect
    }

    /// A color: its swatch, and beside it a field with `hex` in it,
    /// which is `editing` while it is typed over.
    fn swatch(&mut self, color: Color, hex: &str, editing: bool, slot: Slot) -> Placed {
        let rect = self.control_box(slot, self.px(measure::HEX_FIELD_WIDTH));
        self.field(rect, hex, editing, slot.over(ControlPart::Whole));
        let side = self.px(measure::SWATCH);
        let swatch = Rect::new(
            rect.x - self.px(measure::SWATCH_GAP) - side,
            Band::of(slot.row).center(side),
            side,
            side,
        );
        // The color itself, ringed so a swatch the color of the page
        // can still be seen.
        let edge = self.thin_outline(self.ui.divider);
        let solid = Color::new(color.r, color.g, color.b, 1.0);
        self.outlined(swatch, self.pt(measure::SWATCH_RADIUS), solid, edge);
        Placed {
            left: swatch.x,
            parts: vec![(rect, ControlPart::Whole)],
        }
    }

    /// A text field: a box, its text, and a text cursor after the
    /// text while it is being edited. Text too long for the field
    /// keeps its end in view.
    pub(crate) fn field(&mut self, rect: Rect, value: &str, editing: bool, hovered: bool) {
        if editing {
            return self.field_at(rect, value, value.chars().count());
        }
        self.field_box(rect, false, hovered);
        self.field_text(rect, value, false);
    }

    /// A text field being typed in: the box ringed, `value`, and a
    /// text cursor after its first `caret` characters. The text before
    /// the cursor keeps its end in view; the text after it is cut
    /// where the field ends. (The two are shaped apart, so a pair of
    /// letters that kern may move a pixel as the cursor passes
    /// between them.)
    pub(crate) fn field_at(&mut self, rect: Rect, value: &str, caret: usize) {
        self.field_box(rect, true, false);
        let before: String = value.chars().take(caret).collect();
        let after: String = value.chars().skip(caret).collect();
        let pad = self.px(measure::FIELD_PAD);
        let at = rect.x + pad + self.field_text(rect, &before, false);
        self.caret(at, Band::of(rect));
        if after.is_empty() {
            return;
        }
        let size = self.pt(measure::LABEL_PT);
        let room = (rect.x + rect.width - pad - at).max(0.0);
        let shaped = self.text(&after, size, UiWeight::Regular, room);
        self.draw(
            &shaped,
            at,
            Band::of(rect).text_top(size),
            self.ui.input_text,
        );
    }

    /// A text field's box: ringed while it is being edited, lighter
    /// under the pointer when it is not.
    fn field_box(&mut self, rect: Rect, editing: bool, hovered: bool) {
        let ui = self.ui;
        let bg = if hovered && !editing {
            between(ui.popup_bg, ui.popup_selected_bg)
        } else {
            ui.popup_bg
        };
        let edge = if editing {
            Outline {
                width: self.pt(measure::FOCUS_RING),
                color: ui.accent,
            }
        } else {
            self.thin_outline(ui.divider)
        };
        self.outlined(rect, self.pt(measure::RADIUS), bg, edge);
    }

    /// The text in a field, its end kept in view, over the mark of a
    /// selection when all of it is `selected`. Says how wide it is.
    fn field_text(&mut self, rect: Rect, value: &str, selected: bool) -> f32 {
        let size = self.pt(measure::LABEL_PT);
        let pad = self.px(measure::FIELD_PAD);
        let text = self.text_tail(
            value,
            size,
            UiWeight::Regular,
            (rect.width - pad * 2.0 - self.pt(measure::FIELD_CARET_ROOM)).max(0.0),
        );
        if selected {
            let height = (size * measure::SELECTION_PER_TEXT).round();
            let mark = Rect::new(
                rect.x + pad,
                Band::of(rect).center(height),
                text.width,
                height,
            );
            self.fill(mark, self.ui.selection);
        }
        self.draw(
            &text,
            rect.x + pad,
            Band::of(rect).text_top(size),
            self.ui.input_text,
        );
        text.width
    }
}
