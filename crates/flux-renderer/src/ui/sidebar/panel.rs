//! The sidebar's panel as it is drawn: its background and edge, the
//! open group's box, and each tab's highlight, icon, status dot,
//! words and far end. (A group's row is drawn in `group`.)

use super::layout::{Layout, SidebarPlaces, Slot};
use super::sweep::{Track, draw_sweep};
use super::{
    SidebarEntry, SidebarList, SidebarLook, SidebarRow, TabStatus, box_fill, faded, status_mark,
};
use crate::atlas::{Icon, UiWeight};
use crate::ui::kit::{Band, Canvas, Label, Shadow, centered, measure};
use flux_types::{Color, Point, Rect};

mod group;
mod name_field;

/// Which rows are marked: the one in front and the one under the
/// pointer, by their index in the list.
#[derive(Clone, Copy)]
pub(super) struct Marks {
    pub(super) focused: usize,
    pub(super) hovered: Option<usize>,
}

/// The panel as it is drawn this frame, laid out as its layout says,
/// the open group's box lined in `outline`.
pub(super) struct Panel {
    layout: Layout,
    outline: Color,
}

impl Panel {
    pub(super) const fn new(layout: Layout, outline: Color) -> Self {
        Self { layout, outline }
    }

    /// The whole panel: its background, the plus button, the open
    /// group's box, each row down to the last that fits, and its edge.
    /// Says where the plus and the rows were drawn, for the hit.
    pub(super) fn draw(
        &self,
        canvas: &mut Canvas<'_>,
        list: &SidebarList,
        marks: Marks,
    ) -> SidebarPlaces {
        let plus = self.layout.plus_button();
        let mut places = SidebarPlaces::of(self.layout.look.width, plus);
        self.background(canvas);
        if let Some(square) = plus {
            self.plus(canvas, square);
        }
        let in_box = list.box_rows();
        let named = list.name_field_in_list();
        let boxed = in_box.clone().and_then(|rows| self.layout.box_around(rows));
        if let Some(outer) = boxed {
            self.open_box(canvas, outer);
        }
        for (index, row) in list.rows.iter().enumerate() {
            let Some(band) = self.layout.band(index) else {
                break;
            };
            let inside = in_box.as_ref().is_some_and(|rows| rows.contains(&index));
            let slot = Slot {
                index,
                band,
                focused: index == marks.focused,
                hovered: marks.hovered == Some(index),
                boxed: boxed.filter(|_| inside),
            };
            match (row, named.filter(|field| field.row == index)) {
                // In place of its words, its key and its close button.
                (row, Some(field)) => {
                    self.named(canvas, row, slot, field);
                    places.add(slot, None);
                }
                (SidebarRow::Tab(entry), None) => {
                    self.entry(canvas, entry, slot);
                    places.add(slot, self.layout.close_button(slot));
                }
                (SidebarRow::Group(group), None) => {
                    let open = in_box.as_ref().is_some_and(|rows| rows.start == index);
                    self.group(canvas, group, slot, open);
                    places.add(slot, None);
                }
            }
        }
        self.edge(canvas);
        places
    }

    /// The plus button in `square`: lit as a hovered row is when the
    /// look says so, and its icon in the middle, in the rows' color.
    fn plus(&self, canvas: &mut Canvas<'_>, square: Rect) {
        // Which color the mark was drawn in is not needed: the icon is
        // drawn the same on it as off it.
        canvas.tab_mark(square, false, self.layout.look.plus_lit);
        let icon = self.layout.icon;
        let at = Point::new(
            centered(square.x, square.width, icon),
            centered(square.y, square.height, icon),
        );
        canvas.icon(Icon::Plus, at, icon, canvas.ui.tab_text);
    }

    /// The open group's box: a hairline round the rows it holds, with
    /// a faint fill, its corners as much rounder than a highlight's as
    /// it pulls the highlights in.
    fn open_box(&self, canvas: &mut Canvas<'_>, outer: Rect) {
        let ui = canvas.ui;
        let radius = canvas.pt(measure::RADIUS) + self.layout.pull;
        let line = canvas.thin_outline(self.outline);
        canvas.outlined(outer, radius, box_fill(ui), line);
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
        let bg = self.mark(canvas, slot);
        let title_fg = title_color(ui, slot.focused);
        if let Some(sweep) = entry.sweep {
            draw_sweep(canvas, sweep, &self.track(canvas, slot.band));
        }
        let mark = (entry.icon, entry.status);
        self.icon_and_dot(canvas, mark, slot, bg);
        if !self.layout.words() {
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

    /// The mark behind `slot`'s row, if it is the focused or the
    /// hovered one. Says what the row is drawn on: the mark's color,
    /// else the panel's.
    fn mark(&self, canvas: &mut Canvas<'_>, slot: Slot) -> Color {
        let rect = self.layout.highlight(slot);
        let marked = canvas.tab_mark(rect, slot.focused, slot.hovered);
        marked.unwrap_or(canvas.ui.tab_bg)
    }

    /// A row's icon, in the middle of its height, with the status dot
    /// on its lower right corner. `entry_bg` is what the row is drawn
    /// on: the dot is ringed with it.
    fn icon_and_dot(
        &self,
        canvas: &mut Canvas<'_>,
        (kind, status): (Icon, TabStatus),
        slot: Slot,
        entry_bg: Color,
    ) {
        let icon_fg = title_color(canvas.ui, slot.focused);
        let icon = self.layout.icon;
        let icon_x = self.layout.inset + self.layout.pad;
        let icon_y = slot.band.center(icon);
        canvas.icon(kind, Point::new(icon_x, icon_y), icon, icon_fg);
        let Some((color, hollow)) = status_mark(canvas.ui, status) else {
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
