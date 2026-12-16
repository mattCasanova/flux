//! The dialog: a small box in the middle of a dimmed window that
//! asks one question, with a button for each of its two answers.
//!
//! The app decides the words and what an answer does; this file
//! places them, paints them, and says which button a point is on.

use crate::atlas::UiWeight;
use crate::renderer::Renderer;
use crate::ui::kit::controls::{Control, ControlPart};
use crate::ui::kit::{self, Band, Canvas, measure};
use flux_types::{Color, Rect, num};

/// What to ask.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dialog {
    /// The question, or the fact that raises it.
    pub title: String,
    /// What the answer bears on, a line each, under the title.
    pub lines: Vec<String>,
    /// The button that goes ahead.
    pub confirm: String,
    /// The button that leaves everything as it is.
    pub cancel: String,
    /// A dim line beside the buttons: the keys that answer.
    pub hint: String,
}

/// What of the dialog a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogHit {
    /// No dialog there: the dimmed window, or no dialog at all.
    Outside,
    /// The box, but neither button.
    Panel,
    /// The button that goes ahead.
    Confirm,
    /// The button that leaves everything as it is.
    Cancel,
}

/// The dialog on screen: what it asks, where it is, and where its
/// buttons are.
#[derive(Default)]
pub(crate) struct DialogPlace {
    /// Kept to draw it again when only the pointer moved.
    shown: Option<Dialog>,
    rect: Option<Rect>,
    buttons: Vec<(Rect, DialogHit)>,
    /// The button under the pointer, if any.
    hover: Option<DialogHit>,
}

impl Renderer {
    /// Show `dialog` over everything else, or hide it with `None`.
    pub fn set_dialog(&mut self, dialog: Option<&Dialog>) {
        let mut instances = std::mem::take(&mut self.dialog_instances);
        instances.clear();
        self.dialog.buttons.clear();
        self.dialog.rect = None;
        let Some(dialog) = dialog else {
            self.dialog.shown = None;
            self.dialog.hover = None;
            self.dialog_instances = instances;
            self.rebuild_combined_buffer();
            return;
        };
        if self.dialog.shown.as_ref() != Some(dialog) {
            self.dialog.shown = Some(dialog.clone());
        }

        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let (rect, lines) = self.dialog_rect(dialog.lines.len());
        let ui = self.ui.clone();
        let hover = self.dialog.hover;
        let mut canvas = self.canvas(&ui, &mut instances);
        canvas.fill(
            Rect::new(0.0, 0.0, window_w, window_h),
            Color::new(0.0, 0.0, 0.0, measure::SCRIM_ALPHA),
        );
        canvas.panel(rect);
        words(&mut canvas, dialog, rect, lines);
        let buttons = buttons(&mut canvas, dialog, rect, hover);

        self.dialog.rect = Some(rect);
        self.dialog.buttons = buttons;
        self.dialog_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Where a dialog with `lines` lines under its title goes: in the
    /// middle of the window under the titlebar, on whole pixels. Also
    /// says how many of the lines there is room for.
    fn dialog_rect(&self, lines: usize) -> (Rect, usize) {
        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let margin = self.px(measure::DIALOG_MARGIN);
        let pad = self.px(measure::DIALOG_PAD);
        let row = self.px(measure::PANEL_ROW).max(1.0);
        // The title, the buttons, and the space around them.
        let fixed = pad * 3.0 + row + self.px(measure::CONTROL_HEIGHT);
        let gap = self.px(measure::DIALOG_GAP);
        let free_h = window_h - self.content_top - margin * 2.0;
        let fit = num::usize_from_f32(((free_h - fixed - gap) / row).max(0.0));
        let lines = lines.min(fit);
        let body = if lines == 0 {
            0.0
        } else {
            gap + num::f32_from_usize(lines) * row
        };
        let width = self
            .px(measure::DIALOG_WIDTH)
            .min((window_w - margin * 2.0).max(0.0));
        let height = fixed + body;
        let x = ((window_w - width) * 0.5).max(0.0).floor();
        let y = self.content_top + ((window_h - self.content_top - height) * 0.5).max(0.0);
        (Rect::new(x, y.floor(), width, height), lines)
    }

    /// The dialog on screen, if any.
    pub const fn dialog(&self) -> Option<&Dialog> {
        self.dialog.shown.as_ref()
    }

    /// What of the dialog the point (`x`, `y`), in pixels, is over.
    pub fn dialog_hit(&self, x: f32, y: f32) -> DialogHit {
        let inside = |r: &Rect| kit::contains(r, x, y);
        if !self.dialog.rect.as_ref().is_some_and(inside) {
            return DialogHit::Outside;
        }
        self.dialog
            .buttons
            .iter()
            .find(|(rect, _)| inside(rect))
            .map_or(DialogHit::Panel, |(_, hit)| *hit)
    }

    /// Mark the button under the pointer (`over` is what
    /// [`Self::dialog_hit`] said). True if that changed what is on
    /// screen.
    pub fn set_dialog_hover(&mut self, over: DialogHit) -> bool {
        let hover = match over {
            DialogHit::Confirm | DialogHit::Cancel => Some(over),
            DialogHit::Outside | DialogHit::Panel => None,
        };
        if self.dialog.hover == hover {
            return false;
        }
        self.dialog.hover = hover;
        match self.dialog.shown.clone() {
            Some(dialog) => {
                self.set_dialog(Some(&dialog));
                true
            }
            None => false,
        }
    }

    /// The middle of the dialog's button `which`, in pixels: where a
    /// test clicks.
    #[doc(hidden)]
    pub fn dialog_button_center(&self, which: DialogHit) -> Option<(f32, f32)> {
        self.dialog
            .buttons
            .iter()
            .find(|(_, hit)| *hit == which)
            .map(|(rect, _)| (rect.x + rect.width * 0.5, rect.y + rect.height * 0.5))
    }
}

/// The title, and the first `lines` of the lines under it.
fn words(canvas: &mut Canvas<'_>, dialog: &Dialog, rect: Rect, lines: usize) {
    let ui = canvas.ui;
    let pad = canvas.px(measure::DIALOG_PAD);
    let row = canvas.px(measure::PANEL_ROW).max(1.0);
    let left = rect.x + pad;
    let room = (rect.width - pad * 2.0).max(0.0);

    let title_size = canvas.pt(measure::PANEL_TITLE_PT);
    let title = canvas.text(&dialog.title, title_size, UiWeight::Semibold, room);
    let mut band = Band::new(rect.y + pad, row);
    canvas.draw(&title, left, band.text_top(title_size), ui.input_text);

    let size = canvas.pt(measure::LABEL_PT);
    band.top += row + canvas.px(measure::DIALOG_GAP);
    for line in dialog.lines.iter().take(lines) {
        let shaped = canvas.text(line, size, UiWeight::Regular, room);
        canvas.draw(&shaped, left, band.text_top(size), ui.input_dim);
        band.top += row;
    }
}

/// The two buttons along the foot of the box, the one that goes
/// ahead at the right, and the hint in what room is left beside
/// them. Says where each button is.
fn buttons(
    canvas: &mut Canvas<'_>,
    dialog: &Dialog,
    rect: Rect,
    hover: Option<DialogHit>,
) -> Vec<(Rect, DialogHit)> {
    let pad = canvas.px(measure::DIALOG_PAD);
    let height = canvas.px(measure::CONTROL_HEIGHT);
    let row = Rect::new(
        rect.x,
        rect.y + rect.height - pad - height,
        rect.width,
        height,
    );
    let left = rect.x + pad;
    let mut right = rect.x + rect.width - pad;
    let mut placed_at = Vec::new();
    for (label, hit) in [
        (&dialog.confirm, DialogHit::Confirm),
        (&dialog.cancel, DialogHit::Cancel),
    ] {
        let over = (hover == Some(hit)).then_some(ControlPart::Whole);
        let placed = canvas.control(&Control::Button(label.clone()), right, row, over);
        placed_at.extend(placed.parts.iter().map(|(part, _)| (*part, hit)));
        right = placed.left - canvas.px(measure::DIALOG_BUTTON_GAP);
    }
    let size = canvas.pt(measure::DETAIL_PT);
    let hint = canvas.text(
        &dialog.hint,
        size,
        UiWeight::Regular,
        (right - left).max(0.0),
    );
    canvas.draw(
        &hint,
        left,
        Band::of(row).text_top(size),
        canvas.ui.input_dim,
    );
    placed_at
}
