//! Sidebar — the left tab panel. Each entry is an icon with a status
//! dot on its corner, then a title over a dim second line (branch ·
//! folder), then the key that goes to it. The focused entry gets a
//! rounded highlight and accent text.
//!
//! The panel has two widths. Full shows all of that. As a rail it is
//! only as wide as the icons, and the same entries are drawn with
//! their words faded out: [`SidebarLook::labels`] says how far the
//! words are shown, so the rail can open over the panes smoothly.
//! Built from the kit: UI font, shapes, sizes in points.

use crate::atlas::{Icon, UiWeight};
use crate::renderer::Renderer;
use crate::ui::kit::{Band, Canvas, Label, Shadow, centered, measure};
use flux_types::{Color, Point, Rect, num};

/// One tab's sidebar row, prepared by the app.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarEntry {
    /// The entry's first line: the tab's label.
    pub title: String,
    /// Dim second line: "branch · folder" or the cwd.
    pub subtitle: String,
    /// What the dot on the icon says.
    pub status: TabStatus,
    /// What kind of tab it is.
    pub icon: Icon,
    /// The key that goes to it ("⌘1"), shown at the entry's far end.
    /// Empty for none.
    pub hint: String,
    /// The bar along its foot while it works, if it has one.
    pub sweep: Option<Sweep>,
}

/// The bar along the foot of a working entry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sweep {
    /// Work of unknown length: a piece that slides across and starts
    /// again. How far through one crossing it is, from 0 to 1.
    Sliding(f32),
    /// The program says how far along it is, from 0 to 1.
    Filled(f32),
}

/// How the panel is drawn this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidebarLook {
    /// The panel's width now, in pixels.
    pub width: f32,
    /// Where it starts: the bottom of the titlebar, in pixels.
    pub top: f32,
    /// How far the entries' words are shown: 1 in the full panel, 0
    /// in the rail, between the two while the rail opens or closes.
    pub labels: f32,
    /// The panel lies over the panes (the rail, opened): it casts a
    /// shadow on them.
    pub floating: bool,
}

/// The one thing worth knowing about a tab at a glance.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TabStatus {
    /// Nothing to report — no dot.
    #[default]
    Idle,
    /// A command is executing somewhere in this tab.
    Running,
    /// A program is running but has gone quiet and is reading keys:
    /// it is waiting for you. Drawn hollow.
    Waiting,
    /// A command finished here while the tab was in the background.
    Finished,
    /// It finished with a non-zero exit code.
    Failed,
    /// A program here rang the bell while the tab was in the background.
    Bell,
    /// A program here says it has stopped for the person: a
    /// permission, a question, a sign-in.
    NeedsYou,
}

/// Where entry `index`'s close button sits: a square in the middle
/// of the entry's height, just inside the right end of its highlight. One
/// function decides it for drawing and for click hit-testing, so
/// they cannot disagree. `scale` is pixels per point.
///
/// A panel too narrow to hold the button beside the status dot has
/// none: the rect is empty, so nothing is drawn and nothing is hit.
fn close_rect(index: usize, width: f32, top: f32, scale: f32) -> Rect {
    let entry_top = top
        + measure::px(measure::SIDEBAR_TOP_PAD, scale)
        + num::f32_from_usize(index) * measure::px(measure::SIDEBAR_ENTRY, scale);
    let x = width
        - measure::px(measure::SIDEBAR_ENTRY_INSET, scale)
        - measure::px(measure::SIDEBAR_ENTRY_PAD, scale) * 0.5
        - measure::px(measure::CLOSE_BUTTON, scale);
    let text_left = text_left(scale);
    let size = if x < text_left {
        0.0
    } else {
        measure::px(measure::CLOSE_BUTTON, scale)
    };
    Rect::new(
        x.max(0.0),
        entry_top + ((measure::px(measure::SIDEBAR_ENTRY, scale) - size) * 0.5).round(),
        size,
        size,
    )
}

/// Where an entry's words start, in pixels from the panel's left
/// edge: past the icon.
fn text_left(scale: f32) -> f32 {
    measure::px(measure::SIDEBAR_ENTRY_INSET, scale)
        + measure::px(measure::SIDEBAR_ENTRY_PAD, scale)
        + measure::px(measure::SIDEBAR_ICON, scale)
        + measure::px(measure::SIDEBAR_ICON_GAP, scale)
}

/// `color`, shown as far as `shown` (0 to 1) says.
fn faded(color: Color, shown: f32) -> Color {
    Color::new(color.r, color.g, color.b, color.a * shown.clamp(0.0, 1.0))
}

/// The dot for a status: its color, and whether it is drawn hollow.
/// Filled = something is happening or happened; hollow = running,
/// but waiting on you; none = idle.
pub(crate) const fn status_mark(
    ui: &flux_types::UiColors,
    status: TabStatus,
) -> Option<(Color, bool)> {
    match status {
        TabStatus::Idle => None,
        TabStatus::Running => Some((ui.sidebar_running, false)),
        TabStatus::Waiting => Some((ui.sidebar_running, true)),
        TabStatus::Finished => Some((ui.sidebar_finished, false)),
        TabStatus::Failed => Some((ui.sidebar_failed, false)),
        TabStatus::Bell => Some((ui.sidebar_bell, false)),
        TabStatus::NeedsYou => Some((ui.sidebar_blocked, false)),
    }
}

/// A panel `labels` open (0 is the rail, 1 the full panel) shows the
/// close button on its hovered entry: only when fully open. The app
/// asks the same question before it takes a click for the button.
#[must_use]
pub fn sidebar_shows_close(labels: f32) -> bool {
    labels > 0.99
}

/// The panel as it is drawn this frame: how it looks, and the sizes
/// its entries are laid out by, in pixels.
struct Panel {
    look: SidebarLook,
    /// Pixels per point.
    scale: f32,
    window_h: f32,
    /// The height of one entry, and the top of the first.
    entry_h: f32,
    first_top: f32,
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
struct Slot {
    index: usize,
    /// Top and height of the entry.
    band: Band,
    focused: bool,
    hovered: bool,
}

/// The line a working entry's bar runs along: its left end, its
/// length, the y of its middle line, and how thick the bar is.
struct Track {
    left: f32,
    length: f32,
    mid: f32,
    thick: f32,
}

impl Panel {
    fn new(canvas: &Canvas<'_>, look: SidebarLook, scale: f32, window_h: f32) -> Self {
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
    fn background(&self, canvas: &mut Canvas<'_>) {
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
    fn edge(&self, canvas: &mut Canvas<'_>) {
        let line = canvas.hairline();
        let Rect { y, height, .. } = self.rect();
        canvas.fill(
            Rect::new(self.look.width - line, y, line, height),
            canvas.ui.divider,
        );
    }

    /// One entry: its highlight, its bar if it is working, its icon
    /// and status dot, and, once they can be read, its words.
    fn entry(&self, canvas: &mut Canvas<'_>, entry: &SidebarEntry, slot: Slot) {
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

/// The bar along the foot of a working entry.
fn draw_sweep(canvas: &mut Canvas<'_>, sweep: Sweep, track: &Track) {
    if track.length <= 0.0 {
        return;
    }
    match sweep {
        Sweep::Filled(done) => draw_filled(canvas, done, track),
        Sweep::Sliding(at) => draw_comet(canvas, at, track),
    }
}

/// A bar filled as far as `done` (0 to 1), on a faint line that
/// shows how far there is to go.
fn draw_filled(canvas: &mut Canvas<'_>, done: f32, track: &Track) {
    let color = canvas.ui.sidebar_running;
    let thick = track.thick;
    let y = (track.mid - thick * 0.5).round();
    canvas.rounded(
        Rect::new(track.left, y, track.length, thick),
        thick * 0.5,
        Color::new(color.r, color.g, color.b, measure::SWEEP_TRACK_ALPHA),
    );
    let filled = (track.length * done.clamp(0.0, 1.0)).round();
    if filled > 0.0 {
        canvas.rounded(Rect::new(track.left, y, filled, thick), thick * 0.5, color);
    }
}

/// A comet `at` (0 to 1) of the way through its crossing: it sets
/// off gently, crosses, and settles; its tail thins and fades behind
/// a round head.
fn draw_comet(canvas: &mut Canvas<'_>, at: f32, track: &Track) {
    let color = canvas.ui.sidebar_running;
    let at = at.clamp(0.0, 1.0);
    let eased = at * at * (3.0 - 2.0 * at);
    let piece = track.length * measure::SWEEP_PIECE;
    let head = canvas.px(measure::SWEEP_HEAD);
    let thin = canvas.pt(measure::SWEEP_TAIL_THIN).max(1.0);
    // The head's middle runs from just off the left end to just off
    // the right.
    let front = -head + (track.length + piece + head * 2.0) * eased;
    let steps = measure::SWEEP_TAIL_STEPS;
    let step = piece / num::f32_from_usize(steps);
    for n in 0..steps {
        // 0 at the tail's end, 1 at the head.
        let near = num::f32_from_usize(n + 1) / num::f32_from_usize(steps);
        let from = (front - piece + step * num::f32_from_usize(n)).max(0.0);
        let to = (front - piece + step * num::f32_from_usize(n + 1)).min(track.length);
        if to <= from {
            continue;
        }
        let tall = thin + (track.thick - thin) * near;
        canvas.fill(
            Rect::new(track.left + from, track.mid - tall * 0.5, to - from, tall),
            Color::new(color.r, color.g, color.b, near * near),
        );
    }
    if front > -head * 0.5 && front < track.length + head * 0.5 {
        canvas.rounded(
            Rect::new(
                track.left + front - head * 0.5,
                track.mid - head * 0.5,
                head,
                head,
            ),
            head * 0.5,
            color,
        );
    }
}

impl Renderer {
    /// The panel's width as a rail, in pixels: an icon and the space
    /// around it.
    pub fn sidebar_rail_width(&self) -> f32 {
        (self.px(measure::SIDEBAR_ENTRY_INSET) + self.px(measure::SIDEBAR_ENTRY_PAD)) * 2.0
            + self.px(measure::SIDEBAR_ICON)
    }

    /// The clickable rect of entry `index`'s close button, for a panel
    /// `width` wide starting at `top`. Shown only on the hovered entry.
    pub fn sidebar_close_rect(&self, index: usize, width: f32, top: f32) -> Rect {
        close_rect(index, width, top, self.ui_scale)
    }

    /// Height of one sidebar entry in pixels.
    pub fn sidebar_entry_height(&self) -> f32 {
        self.px(measure::SIDEBAR_ENTRY)
    }

    /// Pixels between the titlebar and the first entry.
    pub fn sidebar_top_pad(&self) -> f32 {
        self.px(measure::SIDEBAR_TOP_PAD)
    }

    /// Take the sidebar off the screen.
    pub fn hide_sidebar(&mut self) {
        if self.sidebar_instances.is_empty() {
            return;
        }
        self.sidebar_instances.clear();
        self.rebuild_combined_buffer();
    }

    /// Rebuild the sidebar as `look` says. The panel spans from
    /// `look.top` to the window's bottom.
    ///
    /// `hovered` is the entry under the pointer, if any: it gets a
    /// faint highlight and, in the full panel, a close button in
    /// place of its key (see `sidebar_close_rect`).
    pub fn set_sidebar(
        &mut self,
        entries: &[SidebarEntry],
        focused: usize,
        hovered: Option<usize>,
        look: SidebarLook,
    ) {
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let scale = self.ui_scale;
        let ui = self.ui.clone();

        let mut instances = std::mem::take(&mut self.sidebar_instances);
        instances.clear();
        if look.width > 0.0 && !entries.is_empty() {
            let mut canvas = self.canvas(&ui, &mut instances);
            let panel = Panel::new(&canvas, look, scale, window_h);
            panel.background(&mut canvas);
            for (index, entry) in entries.iter().enumerate() {
                let top = panel.first_top + num::f32_from_usize(index) * panel.entry_h;
                if top + panel.entry_h > window_h {
                    break;
                }
                let slot = Slot {
                    index,
                    band: Band::new(top, panel.entry_h),
                    focused: index == focused,
                    hovered: hovered == Some(index),
                };
                panel.entry(&mut canvas, entry, slot);
            }
            panel.edge(&mut canvas);
        }

        self.sidebar_instances = instances;
        self.rebuild_from_sidebar();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the layout is sums and whole multiples of these sizes, which are exact; a pixel off by any amount is the bug"
    )]
    fn close_button_sits_inside_the_right_end_of_its_entry() {
        // A 480px panel below a 68px titlebar, on a 2x screen.
        let first = close_rect(0, 480.0, 68.0, 2.0);
        assert_eq!(first.width, 36.0);
        assert_eq!(first.height, 36.0);
        // Inside the highlight, which ends 12px from the panel's edge.
        assert!(first.x + first.width < 480.0 - 12.0);
        assert!(first.x + first.width > 480.0 - 40.0);
        // In the middle of the entry's height.
        assert_eq!(first.y + first.height * 0.5, 68.0 + 12.0 + 46.0);

        let third = close_rect(2, 480.0, 68.0, 2.0);
        assert_eq!(third.y, first.y + 2.0 * 92.0);
        assert_eq!(third.x, first.x);
    }

    #[test]
    fn close_button_is_half_the_size_on_a_plain_screen() {
        let button = close_rect(0, 240.0, 34.0, 1.0);
        assert_eq!((button.width, button.height), (18.0, 18.0));
    }

    #[test]
    fn a_very_narrow_panel_has_no_close_button() {
        let button = close_rect(0, 20.0, 0.0, 2.0);
        assert_eq!((button.width, button.height), (0.0, 0.0));
        assert!(button.x >= 0.0);
        // Just wide enough for the dot's slot and the button.
        assert!(close_rect(0, 160.0, 0.0, 2.0).width > 0.0);
    }
}
