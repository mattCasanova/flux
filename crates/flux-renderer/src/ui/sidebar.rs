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

use crate::atlas::{Icon, UiWeight, ui_line_height};
use crate::renderer::Renderer;
use crate::ui::kit::{Canvas, Label, between, measure};
use flux_types::{Color, Rect, num};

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
    let pt = |points: f32| (points * scale).round();
    let entry_top = top
        + pt(measure::SIDEBAR_TOP_PAD)
        + num::f32_from_usize(index) * pt(measure::SIDEBAR_ENTRY);
    let x = width
        - pt(measure::SIDEBAR_ENTRY_INSET)
        - pt(measure::SIDEBAR_ENTRY_PAD) * 0.5
        - pt(measure::CLOSE_BUTTON);
    let text_left = text_left(scale);
    let size = if x < text_left {
        0.0
    } else {
        pt(measure::CLOSE_BUTTON)
    };
    Rect::new(
        x.max(0.0),
        entry_top + ((pt(measure::SIDEBAR_ENTRY) - size) * 0.5).round(),
        size,
        size,
    )
}

/// Where an entry's words start, in pixels from the panel's left
/// edge: past the icon.
fn text_left(scale: f32) -> f32 {
    let pt = |points: f32| (points * scale).round();
    pt(measure::SIDEBAR_ENTRY_INSET)
        + pt(measure::SIDEBAR_ENTRY_PAD)
        + pt(measure::SIDEBAR_ICON)
        + pt(measure::SIDEBAR_ICON_GAP)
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

impl Renderer {
    /// The panel's width as a rail, in pixels: an icon and the space
    /// around it.
    pub fn sidebar_rail_width(&self) -> f32 {
        let pt = |points: f32| self.pt(points).round();
        (pt(measure::SIDEBAR_ENTRY_INSET) + pt(measure::SIDEBAR_ENTRY_PAD)) * 2.0
            + pt(measure::SIDEBAR_ICON)
    }

    /// The clickable rect of entry `index`'s close button, for a panel
    /// `width` wide starting at `top`. Shown only on the hovered entry.
    pub fn sidebar_close_rect(&self, index: usize, width: f32, top: f32) -> Rect {
        close_rect(index, width, top, self.ui_scale)
    }

    /// Height of one sidebar entry in pixels.
    pub fn sidebar_entry_height(&self) -> f32 {
        self.pt(measure::SIDEBAR_ENTRY).round()
    }

    /// Pixels between the titlebar and the first entry.
    pub fn sidebar_top_pad(&self) -> f32 {
        self.pt(measure::SIDEBAR_TOP_PAD).round()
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
        let SidebarLook {
            width,
            top,
            labels,
            floating,
        } = look;
        let window_h = num::f32_from_u32(self.gpu.surface_config.height);
        let entry_h = self.sidebar_entry_height();
        let first_top = top + self.sidebar_top_pad();
        let scale = self.ui_scale;
        let ui = self.ui.clone();

        let mut instances = std::mem::take(&mut self.sidebar_instances);
        instances.clear();
        let mut canvas = Canvas::new(&mut self.atlas, &self.gpu.queue, scale, &ui, &mut instances);
        let inset = canvas.pt(measure::SIDEBAR_ENTRY_INSET).round();
        let pad = canvas.pt(measure::SIDEBAR_ENTRY_PAD).round();

        if width > 0.0 && !entries.is_empty() {
            // Panel background, titlebar to window bottom; over the
            // panes it casts a shadow on them first.
            let panel = Rect::new(0.0, top, width, (window_h - top).max(0.0));
            if floating {
                canvas.shadow(
                    panel,
                    0.0,
                    canvas.pt(measure::SIDEBAR_SHADOW_BLUR),
                    (canvas.pt(measure::SIDEBAR_SHADOW_REACH), 0.0),
                    Color::new(0.0, 0.0, 0.0, measure::SIDEBAR_SHADOW_ALPHA),
                );
            }
            canvas.fill(panel, ui.tab_bg);

            // Hover: the focused color at half strength.
            let hover_bg = between(ui.tab_bg, ui.tab_focused_bg);
            let icon = canvas.pt(measure::SIDEBAR_ICON).round();
            let text_left = text_left(scale);
            let text_right = width - inset - pad;
            // The words are worth drawing once they can be read.
            let words = labels > 0.05;
            let whole = sidebar_shows_close(labels);

            for (idx, entry) in entries.iter().enumerate() {
                let entry_top = first_top + num::f32_from_usize(idx) * entry_h;
                if entry_top + entry_h > window_h {
                    break;
                }
                let is_focused = idx == focused;
                let is_hovered = hovered == Some(idx);
                let bg = if is_focused {
                    Some(ui.tab_focused_bg)
                } else if is_hovered {
                    Some(hover_bg)
                } else {
                    None
                };
                if let Some(bg) = bg {
                    // A hair of space between neighbors' highlights.
                    let gap = canvas.pt(measure::SIDEBAR_ENTRY_GAP).round();
                    canvas.row_mark(
                        Rect::new(
                            inset,
                            entry_top + gap,
                            (width - inset * 2.0).max(0.0),
                            entry_h - gap * 2.0,
                        ),
                        bg,
                    );
                }
                let title_fg = if is_focused {
                    ui.tab_focused_text
                } else {
                    ui.tab_text
                };
                if let Some(sweep) = entry.sweep {
                    let thick = canvas.pt(measure::SWEEP_THICK).round().max(1.0);
                    let sweep_lift = canvas.pt(measure::SWEEP_LIFT).round();
                    let left = inset + pad;
                    let track = (width - left * 2.0).max(0.0);
                    // The bar's middle line: head and tail are
                    // centered on it, whatever their thickness.
                    let mid = entry_top + entry_h - sweep_lift - thick * 0.5;
                    let color = ui.sidebar_running;
                    let faded = |alpha: f32| Color::new(color.r, color.g, color.b, alpha);
                    match sweep {
                        // A bar filled so far, on a faint line that
                        // shows how far there is to go.
                        Sweep::Filled(done) if track > 0.0 => {
                            let y = (mid - thick * 0.5).round();
                            canvas.rounded(
                                Rect::new(left, y, track, thick),
                                thick * 0.5,
                                faded(measure::SWEEP_TRACK_ALPHA),
                            );
                            let filled = (track * done.clamp(0.0, 1.0)).round();
                            if filled > 0.0 {
                                canvas.rounded(
                                    Rect::new(left, y, filled, thick),
                                    thick * 0.5,
                                    color,
                                );
                            }
                        }
                        // A comet: it sets off gently, crosses, and
                        // settles; its tail thins and fades behind a
                        // round head.
                        Sweep::Sliding(at) if track > 0.0 => {
                            let at = at.clamp(0.0, 1.0);
                            let eased = at * at * (3.0 - 2.0 * at);
                            let piece = track * measure::SWEEP_PIECE;
                            let head = canvas.pt(measure::SWEEP_HEAD).round();
                            let thin = canvas.pt(measure::SWEEP_TAIL_THIN).max(1.0);
                            // The head's middle runs from just off
                            // the left end to just off the right.
                            let front = -head + (track + piece + head * 2.0) * eased;
                            let steps = measure::SWEEP_TAIL_STEPS;
                            let step = piece / num::f32_from_usize(steps);
                            for n in 0..steps {
                                // 0 at the tail's end, 1 at the head.
                                let near = num::f32_from_usize(n + 1) / num::f32_from_usize(steps);
                                let from = (front - piece + step * num::f32_from_usize(n)).max(0.0);
                                let to =
                                    (front - piece + step * num::f32_from_usize(n + 1)).min(track);
                                if to <= from {
                                    continue;
                                }
                                let tall = thin + (thick - thin) * near;
                                canvas.fill(
                                    Rect::new(left + from, mid - tall * 0.5, to - from, tall),
                                    faded(near * near),
                                );
                            }
                            if front > -head * 0.5 && front < track + head * 0.5 {
                                canvas.rounded(
                                    Rect::new(
                                        left + front - head * 0.5,
                                        mid - head * 0.5,
                                        head,
                                        head,
                                    ),
                                    head * 0.5,
                                    color,
                                );
                            }
                        }
                        Sweep::Filled(_) | Sweep::Sliding(_) => {}
                    }
                }

                // The icon, in the middle of the entry's height, with
                // the status dot on its lower right corner. Filled =
                // something is happening or happened; hollow =
                // running, but waiting on you; none = idle.
                let icon_x = inset + pad;
                let icon_y = entry_top + ((entry_h - icon) * 0.5).round();
                canvas.icon(entry.icon, icon_x, icon_y, icon, title_fg);
                let dot = status_mark(&ui, entry.status);
                if let Some((color, hollow)) = dot {
                    let size = canvas.pt(measure::STATUS_DOT).round();
                    let reach = canvas.pt(measure::STATUS_DOT_REACH).round();
                    let rect = Rect::new(
                        icon_x + icon - size + reach,
                        icon_y + icon - size + reach,
                        size,
                        size,
                    );
                    // A ring of the entry's own background, so the dot
                    // reads as sitting on the icon, not as part of it.
                    let ring = canvas.pt(measure::STATUS_DOT_RING).round();
                    canvas.dot(
                        Rect::new(
                            rect.x - ring,
                            rect.y - ring,
                            size + ring * 2.0,
                            size + ring * 2.0,
                        ),
                        bg.unwrap_or(ui.tab_bg),
                        false,
                    );
                    canvas.dot(rect, color, hollow);
                }
                if !words {
                    continue;
                }

                // The far end: the close button on the hovered entry,
                // else the key that goes to the tab. The words stop
                // short of whichever is there.
                let mut room = text_right - text_left;
                let button = close_rect(idx, width, top, scale);
                if whole && is_hovered && button.width > 0.0 {
                    let x = canvas.pt(measure::CLOSE_ICON).round();
                    canvas.icon(
                        Icon::X,
                        button.x + ((button.width - x) * 0.5).round(),
                        button.y + ((button.height - x) * 0.5).round(),
                        x,
                        ui.tab_text,
                    );
                    room = button.x - canvas.pt(measure::CLOSE_GAP) - text_left;
                } else if !entry.hint.is_empty() {
                    let size = canvas.pt(measure::DETAIL_PT);
                    let hint = canvas.text(&entry.hint, size, UiWeight::Regular, room.max(0.0));
                    let hint_left = text_right - hint.width;
                    if hint_left - canvas.pt(measure::CLOSE_GAP) > text_left + icon * 2.0 {
                        canvas.draw(
                            &hint,
                            hint_left,
                            entry_top + ((entry_h - ui_line_height(size)) * 0.5).round(),
                            faded(ui.input_dim, labels),
                        );
                        room = hint_left - canvas.pt(measure::CLOSE_GAP) - text_left;
                    }
                }

                let weight = if is_focused {
                    UiWeight::Semibold
                } else {
                    UiWeight::Regular
                };
                let room = room.max(0.0);
                canvas.label(
                    Label {
                        text: &entry.title,
                        detail: &entry.subtitle,
                        weight,
                        color: faded(title_fg, labels),
                        detail_color: faded(ui.input_dim, labels),
                    },
                    text_left,
                    Rect::new(text_left, entry_top, room, entry_h),
                    room,
                );
            }

            // Hairline between panel and content.
            let line = canvas.pt(measure::HAIRLINE).round().max(1.0);
            canvas.fill(
                Rect::new(width - line, top, line, (window_h - top).max(0.0)),
                ui.divider,
            );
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
