//! The sidebar's panel as it is drawn: its background and edge, and
//! each entry's highlight, icon, status dot, words and far end.

use super::sweep::{Track, draw_sweep};
use super::{
    SidebarEntry, SidebarLook, close_rect, faded, sidebar_shows_close, status_mark, text_left,
};
use crate::atlas::{Icon, UiWeight};
use crate::ui::kit::{Band, Canvas, Label, Shadow, centered, measure};
use flux_types::{Color, Point, Rect};

/// The panel as it is drawn this frame: how it looks, and the sizes
/// its entries are laid out by, in pixels.
pub(super) struct Panel {
    look: SidebarLook,
    /// Pixels per point.
    scale: f32,
    window_h: f32,
    /// The height of one entry, and the top of the first.
    pub(super) entry_h: f32,
    pub(super) first_top: f32,
    /// Space between the panel's edge and an entry's highlight, and
    /// inside the highlight left and right of its content.
    inset: f32,
    pad: f32,
    icon: f32,
    /// Where an entry's words start and where they must end.
    text_left: f32,
    text_right: f32,
}

/// One entry's place in the panel, and how it stands.
#[derive(Clone, Copy)]
pub(super) struct Slot {
    pub(super) index: usize,
    /// Top and height of the entry.
    pub(super) band: Band,
    pub(super) focused: bool,
    pub(super) hovered: bool,
}

impl Panel {
    pub(super) fn new(canvas: &Canvas<'_>, look: SidebarLook, scale: f32, window_h: f32) -> Self {
        let (inset, pad) = (
            canvas.px(measure::SIDEBAR_ENTRY_INSET),
            canvas.px(measure::SIDEBAR_ENTRY_PAD),
        );
        Self {
            look,
            scale,
            window_h,
            entry_h: canvas.px(measure::SIDEBAR_ENTRY),
            first_top: look.top + canvas.px(measure::SIDEBAR_TOP_PAD),
            inset,
            pad,
            icon: canvas.px(measure::SIDEBAR_ICON),
            text_left: text_left(scale),
            text_right: look.width - inset - pad,
        }
    }

    /// The whole panel, titlebar to window bottom.
    fn rect(&self) -> Rect {
        let SidebarLook { width, top, .. } = self.look;
        Rect::new(0.0, top, width, (self.window_h - top).max(0.0))
    }

    /// The panel's background; over the panes it casts a shadow on
    /// them first.
    pub(super) fn background(&self, canvas: &mut Canvas<'_>) {
        if self.look.floating {
            let shadow = Shadow {
                blur: canvas.pt(measure::SIDEBAR_SHADOW_BLUR),
                right: canvas.pt(measure::SIDEBAR_SHADOW_REACH),
                down: 0.0,
                color: Color::new(0.0, 0.0, 0.0, measure::SIDEBAR_SHADOW_ALPHA),
            };
            canvas.shadow(self.rect(), 0.0, shadow);
        }
        canvas.fill(self.rect(), canvas.ui.tab_bg);
    }

    /// The hairline between the panel and the content beside it.
    pub(super) fn edge(&self, canvas: &mut Canvas<'_>) {
        let line = canvas.hairline();
        let Rect { y, height, .. } = self.rect();
        canvas.fill(
            Rect::new(self.look.width - line, y, line, height),
            canvas.ui.divider,
        );
    }

    /// One entry: its highlight, its bar if it is working, its icon
    /// and status dot, and, once they can be read, its words.
    pub(super) fn entry(&self, canvas: &mut Canvas<'_>, entry: &SidebarEntry, slot: Slot) {
        let ui = canvas.ui;
        // A hair of space between neighbors' highlights.
        let gap = canvas.px(measure::SIDEBAR_ENTRY_GAP);
        let highlight = Rect::new(
            self.inset,
            slot.band.top + gap,
            (self.look.width - self.inset * 2.0).max(0.0),
            self.entry_h - gap * 2.0,
        );
        let bg = canvas.tab_mark(highlight, slot.focused, slot.hovered);
        let title_fg = title_color(ui, slot.focused);
        if let Some(sweep) = entry.sweep {
            draw_sweep(canvas, sweep, &self.track(canvas, slot.band));
        }
        self.icon_and_dot(canvas, entry, slot, bg.unwrap_or(ui.tab_bg));
        // The words are worth drawing once they can be read.
        let words = self.look.labels > 0.05;
        if !words {
            return;
        }
        let room = self.far_end_and_room(canvas, entry, slot).max(0.0);
        let weight = if slot.focused {
            UiWeight::Semibold
        } else {
            UiWeight::Regular
        };
        canvas.label(
            Label {
                text: &entry.title,
                detail: &entry.subtitle,
                weight,
                color: faded(title_fg, self.look.labels),
                detail_color: faded(ui.input_dim, self.look.labels),
            },
            self.text_left,
            Rect::new(self.text_left, slot.band.top, room, self.entry_h),
            room,
        );
    }

    /// Where the bar of a working entry in `band` runs.
    fn track(&self, canvas: &Canvas<'_>, band: Band) -> Track {
        let thick = canvas.px(measure::SWEEP_THICK).max(1.0);
        let stands_off = canvas.px(measure::SWEEP_LIFT);
        let left = self.inset + self.pad;
        Track {
            left,
            length: (self.look.width - left * 2.0).max(0.0),
            // The bar's middle line: head and tail are centered on
            // it, whatever their thickness.
            mid: band.top + band.height - stands_off - thick * 0.5,
            thick,
        }
    }

    /// The icon, in the middle of the entry's height, with the
    /// status dot on its lower right corner. `entry_bg` is what the
    /// entry is drawn on: the dot is ringed with it.
    fn icon_and_dot(
        &self,
        canvas: &mut Canvas<'_>,
        entry: &SidebarEntry,
        slot: Slot,
        entry_bg: Color,
    ) {
        let icon_fg = title_color(canvas.ui, slot.focused);
        let icon = self.icon;
        let icon_x = self.inset + self.pad;
        let icon_y = slot.band.center(icon);
        canvas.icon(entry.icon, Point::new(icon_x, icon_y), icon, icon_fg);
        let Some((color, hollow)) = status_mark(canvas.ui, entry.status) else {
            return;
        };
        let size = canvas.px(measure::STATUS_DOT);
        let reach = canvas.px(measure::STATUS_DOT_REACH);
        let rect = Rect::new(
            icon_x + icon - size + reach,
            icon_y + icon - size + reach,
            size,
            size,
        );
        // A ring of the entry's own background, so the dot reads as
        // sitting on the icon, not as part of it.
        let ring = canvas.px(measure::STATUS_DOT_RING);
        let around = Rect::new(
            rect.x - ring,
            rect.y - ring,
            size + ring * 2.0,
            size + ring * 2.0,
        );
        canvas.dot(around, entry_bg, false);
        canvas.dot(rect, color, hollow);
    }

    /// Draw the entry's far end: the close button on the hovered
    /// entry, else the key that goes to the tab. Says how many pixels
    /// are left for the words, which stop short of whichever is
    /// there. (The key's width is known only once it is shaped, so
    /// the room cannot be worked out first.)
    fn far_end_and_room(&self, canvas: &mut Canvas<'_>, entry: &SidebarEntry, slot: Slot) -> f32 {
        let ui = canvas.ui;
        let room = self.text_right - self.text_left;
        let close_gap = canvas.pt(measure::CLOSE_GAP);
        let button = close_rect(slot.index, self.look.width, self.look.top, self.scale);
        if sidebar_shows_close(self.look.labels) && slot.hovered && button.width > 0.0 {
            let x = canvas.px(measure::CLOSE_ICON);
            let at = Point::new(
                centered(button.x, button.width, x),
                centered(button.y, button.height, x),
            );
            canvas.icon(Icon::X, at, x, ui.tab_text);
            return button.x - close_gap - self.text_left;
        }
        if entry.hint.is_empty() {
            return room;
        }
        let size = canvas.pt(measure::DETAIL_PT);
        let hint = canvas.text(&entry.hint, size, UiWeight::Regular, room.max(0.0));
        let hint_left = self.text_right - hint.width;
        // A key that would crowd the words out is left off.
        let fits = hint_left - close_gap > self.text_left + self.icon * 2.0;
        if !fits {
            return room;
        }
        let color = faded(ui.input_dim, self.look.labels);
        canvas.draw(&hint, hint_left, slot.band.text_top(size), color);
        hint_left - close_gap - self.text_left
    }
}

/// The color of an entry's icon and title.
const fn title_color(ui: &flux_types::UiColors, focused: bool) -> Color {
    if focused {
        ui.tab_focused_text
    } else {
        ui.tab_text
    }
}
