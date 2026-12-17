//! The sidebar's panel as it is drawn: its background and edge, and
//! each entry's highlight, icon, status dot, words and far end.

use super::layout::{Layout, Slot};
use super::sweep::{Track, draw_sweep};
use super::{SidebarEntry, SidebarLook, faded, status_mark};
use crate::atlas::{Icon, UiWeight};
use crate::ui::kit::{Band, Canvas, Label, Shadow, centered, measure};
use flux_types::{Color, Point, Rect};

/// The panel as it is drawn this frame, laid out as its layout says.
pub(super) struct Panel {
    layout: Layout,
}

impl Panel {
    pub(super) const fn new(layout: Layout) -> Self {
        Self { layout }
    }

    /// The whole panel, titlebar to window bottom.
    fn rect(&self) -> Rect {
        let SidebarLook { width, top, .. } = self.layout.look;
        Rect::new(0.0, top, width, (self.layout.window_h - top).max(0.0))
    }

    /// The panel's background; over the panes it casts a shadow on
    /// them first.
    pub(super) fn background(&self, canvas: &mut Canvas<'_>) {
        if self.layout.look.floating {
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
            Rect::new(self.layout.look.width - line, y, line, height),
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
            self.layout.inset,
            slot.band.top + gap,
            (self.layout.look.width - self.layout.inset * 2.0).max(0.0),
            self.layout.entry_h - gap * 2.0,
        );
        let bg = canvas.tab_mark(highlight, slot.focused, slot.hovered);
        let title_fg = title_color(ui, slot.focused);
        if let Some(sweep) = entry.sweep {
            draw_sweep(canvas, sweep, &self.track(canvas, slot.band));
        }
        self.icon_and_dot(canvas, entry, slot, bg.unwrap_or(ui.tab_bg));
        // The words are worth drawing once they can be read.
        let words = self.layout.look.labels > 0.05;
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
                color: faded(title_fg, self.layout.look.labels),
                detail_color: faded(ui.input_dim, self.layout.look.labels),
            },
            self.layout.text_left,
            Rect::new(
                self.layout.text_left,
                slot.band.top,
                room,
                self.layout.entry_h,
            ),
            room,
        );
    }

    /// Where the bar of a working entry in `band` runs.
    fn track(&self, canvas: &Canvas<'_>, band: Band) -> Track {
        let thick = canvas.px(measure::SWEEP_THICK).max(1.0);
        let stands_off = canvas.px(measure::SWEEP_LIFT);
        let left = self.layout.inset + self.layout.pad;
        Track {
            left,
            length: (self.layout.look.width - left * 2.0).max(0.0),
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
        let icon = self.layout.icon;
        let icon_x = self.layout.inset + self.layout.pad;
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
        let room = self.layout.text_right - self.layout.text_left;
        let close_gap = canvas.pt(measure::CLOSE_GAP);
        if let Some(button) = self.layout.close_button(slot) {
            let x = canvas.px(measure::CLOSE_ICON);
            let at = Point::new(
                centered(button.x, button.width, x),
                centered(button.y, button.height, x),
            );
            canvas.icon(Icon::X, at, x, ui.tab_text);
            return button.x - close_gap - self.layout.text_left;
        }
        if entry.hint.is_empty() {
            return room;
        }
        let size = canvas.pt(measure::DETAIL_PT);
        let hint = canvas.text(&entry.hint, size, UiWeight::Regular, room.max(0.0));
        let hint_left = self.layout.text_right - hint.width;
        // A key that would crowd the words out is left off.
        let fits = hint_left - close_gap > self.layout.text_left + self.layout.icon * 2.0;
        if !fits {
            return room;
        }
        let color = faded(ui.input_dim, self.layout.look.labels);
        canvas.draw(&hint, hint_left, slot.band.text_top(size), color);
        hint_left - close_gap - self.layout.text_left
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
