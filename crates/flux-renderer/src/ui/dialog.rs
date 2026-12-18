//! The dialog: a small box in the middle of a dimmed window that
//! asks one question, with a button for each of its two answers.
//!
//! The app decides the words and what an answer does; this file
//! places them, paints them, and says which button a point is on.

use crate::atlas::UiWeight;
use crate::renderer::Renderer;
use crate::ui::kit::controls::{Control, ControlPart};
use crate::ui::kit::{Band, Canvas, Screen, measure};
use flux_types::{Color, Node, Rect, num};

pub use flux_types::{Dialog, DialogHit};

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
    /// What the dialog up was drawn from. None draws it again.
    kept: Option<Kept>,
}

/// What a dialog was drawn from, so the same one is not sent again.
struct Kept {
    hover: Option<DialogHit>,
    window: (u32, u32),
    top: u32,
    screen: Screen,
}

/// What a dialog is asked to show.
struct Asked<'a> {
    dialog: &'a Dialog,
    hover: Option<DialogHit>,
    window: (u32, u32),
    top: f32,
    screen: &'a Screen,
}

impl DialogPlace {
    /// The glyphs are stale: draw the dialog again the next time.
    pub(crate) fn stale(&mut self) {
        self.kept = None;
    }

    /// The button under the pointer, read by the next draw.
    pub(crate) const fn set_hover(&mut self, hover: Option<DialogHit>) {
        self.hover = hover;
    }

    /// Whether the dialog up was drawn from `ask`.
    fn same(&self, ask: &Asked<'_>) -> bool {
        let Some(kept) = &self.kept else {
            return false;
        };
        self.shown.as_ref() == Some(ask.dialog)
            && kept.hover == ask.hover
            && kept.window == ask.window
            && kept.top == ask.top.to_bits()
            && kept.screen == *ask.screen
    }
}

/// How roomy a dialog is laid out: the space inside its edge, and
/// the space kept between it and the window's edge.
#[derive(Clone, Copy)]
struct Room {
    pad: f32,
    margin: f32,
}

impl Renderer {
    /// Show `dialog` over everything else, or hide it with `None`.
    ///
    /// False when the window is too small for it: with its padding
    /// shrunk, its hint and the lines under its title left out, a
    /// button would still lie outside the window, where no click
    /// reaches. Nothing is drawn then, and the caller must ask some
    /// other way.
    pub fn set_dialog(&mut self, dialog: Option<&Dialog>) -> bool {
        let Some(dialog) = dialog else {
            self.clear_dialog();
            return true;
        };
        let hover = self.dialog.hover;
        let window = (
            self.gpu.surface_config.width,
            self.gpu.surface_config.height,
        );
        let top = self.content_top;
        let screen = self.screen();
        if self.dialog.same(&Asked {
            dialog,
            hover,
            window,
            top,
            screen: &screen,
        }) {
            return true;
        }
        if !self.fit_dialog(dialog) {
            self.clear_dialog();
            return false;
        }
        self.dialog.shown = Some(dialog.clone());
        self.dialog.kept = Some(Kept {
            hover,
            window,
            top: top.to_bits(),
            screen,
        });
        self.rebuild_combined_buffer();
        true
    }

    /// Take the dialog down and send that.
    fn clear_dialog(&mut self) {
        self.dialog_instances.clear();
        self.dialog.buttons.clear();
        self.dialog.rect = None;
        self.dialog.shown = None;
        self.dialog.hover = None;
        self.dialog.kept = None;
        self.rebuild_combined_buffer();
    }

    /// Draw `dialog` roomy, or failing that tight. False if neither
    /// fits the window.
    fn fit_dialog(&mut self, dialog: &Dialog) -> bool {
        let roomy = Room {
            pad: self.px(measure::DIALOG_PAD),
            margin: self.px(measure::DIALOG_MARGIN),
        };
        let tight = Room {
            pad: self.px(measure::DIALOG_PAD_TIGHT),
            margin: 0.0,
        };
        self.draw_dialog(dialog, roomy) || self.draw_dialog(dialog, tight)
    }

    /// Draw `dialog` as roomy as `room` says, in place of what was
    /// drawn of it before, and note where it and its buttons are.
    /// False if the box or a button does not lie wholly inside the
    /// window.
    fn draw_dialog(&mut self, dialog: &Dialog, room: Room) -> bool {
        let mut instances = std::mem::take(&mut self.dialog_instances);
        instances.clear();
        let window = Rect::new(
            0.0,
            0.0,
            num::f32_from_u32(self.gpu.surface_config.width),
            num::f32_from_u32(self.gpu.surface_config.height),
        );
        let (rect, lines) = self.dialog_rect(dialog.lines.len(), room);
        let ui = self.ui.clone();
        let hover = self.dialog.hover;
        let mut canvas = self.canvas(&ui, &mut instances);
        canvas.fill(window, Color::new(0.0, 0.0, 0.0, measure::SCRIM_ALPHA));
        canvas.panel(rect);
        words(&mut canvas, dialog, rect, (room.pad, lines));
        let buttons = buttons(&mut canvas, dialog, rect, room.pad, hover);
        let inside = |inner: &Rect, outer: &Rect| {
            inner.x >= outer.x
                && inner.y >= outer.y
                && inner.x + inner.width <= outer.x + outer.width
                && inner.y + inner.height <= outer.y + outer.height
        };
        let fits =
            inside(&rect, &window) && buttons.iter().all(|(button, _)| inside(button, &rect));
        self.dialog.rect = Some(rect);
        self.dialog.buttons = buttons;
        self.dialog_instances = instances;
        fits
    }

    /// Where a dialog with `lines` lines under its title goes: in the
    /// middle of the window under the titlebar, on whole pixels. Also
    /// says how many of the lines there is room for.
    fn dialog_rect(&self, lines: usize, room: Room) -> (Rect, usize) {
        let window_w = num::f32_from_u32(self.gpu.surface_config.width);
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let Room { pad, margin } = room;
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
    ///
    /// The box is the parent and answers [`DialogHit::Panel`] where
    /// neither button is. The first button listed is the one in
    /// front. A point outside the box is [`DialogHit::Outside`].
    pub fn dialog_hit(&self, x: f32, y: f32) -> DialogHit {
        let Some(area) = self.dialog.rect else {
            return DialogHit::Outside;
        };
        let tree = dialog_tree(area, &self.dialog.buttons);
        let Some(hit) = tree.hit(x, y) else {
            return DialogHit::Outside;
        };
        *hit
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
            Some(dialog) => self.set_dialog(Some(&dialog)),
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

/// The title, and the first `lines` of the lines under it, `pad`
/// pixels inside the box.
fn words(canvas: &mut Canvas<'_>, dialog: &Dialog, rect: Rect, (pad, lines): (f32, usize)) {
    let ui = canvas.ui;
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

/// The two buttons along the foot of the box, `pad` pixels inside
/// it, the one that goes ahead at the right; and the hint beside
/// them, when there is room for all of it. Says where each button is.
fn buttons(
    canvas: &mut Canvas<'_>,
    dialog: &Dialog,
    rect: Rect,
    pad: f32,
    hover: Option<DialogHit>,
) -> Vec<(Rect, DialogHit)> {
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
    // A hint cut short says nothing: all of it, or none.
    let size = canvas.pt(measure::DETAIL_PT);
    let hint = canvas.text(&dialog.hint, size, UiWeight::Regular, f32::MAX);
    if hint.width <= right - left {
        canvas.draw(
            &hint,
            left,
            Band::of(row).text_top(size),
            canvas.ui.input_dim,
        );
    }
    placed_at
}

/// The box as a parent, and each button as a child.
///
/// `buttons` are in window coordinates, in the order they were
/// listed. A child sits inside the box: its origin is the box's
/// top-left. The first button is the one in front. The box answers
/// [`DialogHit::Panel`].
fn dialog_tree(area: Rect, buttons: &[(Rect, DialogHit)]) -> Node<DialogHit> {
    let mut panel = Node::new(area, Some(DialogHit::Panel));
    // Push back to front, so the first button listed is the one in front.
    let mut back_to_front = buttons.to_vec();
    back_to_front.reverse();
    for (place, hit) in back_to_front {
        let at = (place.x - area.x, place.y - area.y);
        panel.push(Node::new(
            Rect::new(at.0, at.1, place.width, place.height),
            Some(hit),
        ));
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::{DialogHit, dialog_tree};
    use flux_types::Rect;

    /// The first button listed is in front of the second, and both
    /// are in front of the box. Outside the box, nobody answers.
    #[test]
    fn the_first_button_is_in_front_of_the_second_and_the_box() {
        let area = Rect::new(100.0, 80.0, 400.0, 200.0);
        let confirm = Rect::new(280.0, 220.0, 90.0, 28.0);
        let cancel = Rect::new(180.0, 220.0, 120.0, 28.0);
        let tree = dialog_tree(
            area,
            &[(confirm, DialogHit::Confirm), (cancel, DialogHit::Cancel)],
        );
        assert_eq!(
            tree.hit(290.0, 230.0).copied(),
            Some(DialogHit::Confirm),
            "the first button, where the second also lies"
        );
        assert_eq!(
            tree.hit(200.0, 230.0).copied(),
            Some(DialogHit::Cancel),
            "the second button, past the first"
        );
        assert_eq!(
            tree.hit(120.0, 100.0).copied(),
            Some(DialogHit::Panel),
            "the box"
        );
        assert_eq!(tree.hit(50.0, 100.0).copied(), None, "outside the box");
        assert_eq!(
            tree.hit(confirm.x, confirm.y).copied(),
            Some(DialogHit::Confirm),
            "the first button's left and top edges"
        );
        assert_eq!(
            tree.hit(300.0, confirm.y + confirm.height).copied(),
            Some(DialogHit::Panel),
            "the first button's bottom edge is the box"
        );
    }
}
