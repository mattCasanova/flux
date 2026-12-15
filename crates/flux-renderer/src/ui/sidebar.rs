//! Sidebar — the left tab panel (replaces the top tab bar,
//! sidebar-direction.md). Two-line entries: title, then a dim
//! subtitle (branch · folder). A running-command dot sits before the
//! title; the focused entry gets a rounded highlight and accent
//! text. Built from the kit: UI font, shapes, sizes in points.

use crate::atlas::{Icon, UiWeight, ui_line_height};
use crate::renderer::Renderer;
use crate::ui::kit;
use flux_types::{Color, Rect};

/// One tab's sidebar row, prepared by the app.
#[derive(Debug, Clone, PartialEq)]
pub struct SidebarEntry {
    pub title: String,
    /// Dim second line: "branch · folder" or the cwd.
    pub subtitle: String,
    /// What the dot before the title says.
    pub status: TabStatus,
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
}

/// The sidebar's measures, in points.
const TOP_PAD_PT: f32 = 6.0;
/// Height of one entry: a title line over a dim line.
const ENTRY_PT: f32 = 46.0;
/// Space between the panel's edge and an entry's highlight.
const ENTRY_INSET_PT: f32 = 6.0;
const ENTRY_RADIUS_PT: f32 = 7.0;
/// Space inside the highlight, left and right of its content.
const ENTRY_PAD_PT: f32 = 10.0;
/// The status dot and the slot kept for it before the text.
const DOT_PT: f32 = 7.0;
const DOT_SLOT_PT: f32 = 16.0;
const TITLE_PT: f32 = 13.0;
const SUBTITLE_PT: f32 = 11.0;
/// The close button: a square.
const CLOSE_PT: f32 = 18.0;
const CLOSE_ICON_PT: f32 = 13.0;

/// Where entry `index`'s close button sits: a square in the middle
/// of the entry's height, just inside the right end of its highlight. One
/// function decides it for drawing and for click hit-testing, so
/// they cannot disagree. `scale` is pixels per point.
///
/// A panel too narrow to hold the button beside the status dot has
/// none: the rect is empty, so nothing is drawn and nothing is hit.
fn close_rect(index: usize, width: f32, top: f32, scale: f32) -> Rect {
    let pt = |points: f32| (points * scale).round();
    let entry_top = top + pt(TOP_PAD_PT) + index as f32 * pt(ENTRY_PT);
    let x = width - pt(ENTRY_INSET_PT) - pt(ENTRY_PAD_PT) * 0.5 - pt(CLOSE_PT);
    let text_left = pt(ENTRY_INSET_PT) + pt(ENTRY_PAD_PT) + pt(DOT_SLOT_PT);
    let size = if x < text_left { 0.0 } else { pt(CLOSE_PT) };
    Rect::new(
        x.max(0.0),
        entry_top + ((pt(ENTRY_PT) - size) * 0.5).round(),
        size,
        size,
    )
}

impl Renderer {
    /// The clickable rect of entry `index`'s close button, for a panel
    /// `width` wide starting at `top`. Shown only on the hovered entry.
    pub fn sidebar_close_rect(&self, index: usize, width: f32, top: f32) -> Rect {
        close_rect(index, width, top, self.ui_scale)
    }

    /// Height of one sidebar entry in pixels.
    pub fn sidebar_entry_height(&self) -> f32 {
        self.pt(ENTRY_PT).round()
    }

    /// Pixels between the titlebar and the first entry.
    pub fn sidebar_top_pad(&self) -> f32 {
        self.pt(TOP_PAD_PT).round()
    }

    pub fn hide_sidebar(&mut self) {
        if self.sidebar_instances.is_empty() {
            return;
        }
        self.sidebar_instances.clear();
        self.rebuild_combined_buffer();
    }

    /// Rebuild the sidebar. `width` is the panel's pixel width; the
    /// panel spans from `top` (below the titlebar) to the window
    /// bottom.
    ///
    /// `hovered` is the entry under the pointer, if any: it gets a
    /// faint highlight and a close button (see `sidebar_close_rect`).
    pub fn set_sidebar(
        &mut self,
        entries: &[SidebarEntry],
        focused: usize,
        hovered: Option<usize>,
        width: f32,
        top: f32,
    ) {
        let window_h = self.gpu.surface_config.height as f32;
        let entry_h = self.sidebar_entry_height();
        let first_top = top + self.sidebar_top_pad();
        let inset = self.pt(ENTRY_INSET_PT).round();
        let pad = self.pt(ENTRY_PAD_PT).round();
        let ui = self.ui.clone();

        let mut instances = std::mem::take(&mut self.sidebar_instances);
        instances.clear();

        if width > 0.0 && !entries.is_empty() {
            // Panel background, titlebar to window bottom.
            let panel = Rect::new(0.0, top, width, (window_h - top).max(0.0));
            instances.push(kit::fill(panel, ui.tab_bg));

            // Hover: the focused color at half strength.
            let hover_bg = Color::new(
                (ui.tab_bg.r + ui.tab_focused_bg.r) * 0.5,
                (ui.tab_bg.g + ui.tab_focused_bg.g) * 0.5,
                (ui.tab_bg.b + ui.tab_focused_bg.b) * 0.5,
                1.0,
            );
            let title_size = self.pt(TITLE_PT);
            let subtitle_size = self.pt(SUBTITLE_PT);
            let text_left = inset + pad + self.pt(DOT_SLOT_PT).round();
            let text_right = width - inset - pad;

            for (idx, entry) in entries.iter().enumerate() {
                let entry_top = first_top + idx as f32 * entry_h;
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
                    let gap = self.pt(1.0).round();
                    instances.push(kit::rounded(
                        Rect::new(
                            inset,
                            entry_top + gap,
                            (width - inset * 2.0).max(0.0),
                            entry_h - gap * 2.0,
                        ),
                        self.pt(ENTRY_RADIUS_PT),
                        bg,
                    ));
                }

                // The two lines sit together in the middle of the entry.
                let title_line = ui_line_height(title_size);
                let subtitle_line = ui_line_height(subtitle_size);
                // An entry with nothing to say below has its title alone
                // in the middle.
                let lines = if entry.subtitle.is_empty() {
                    title_line
                } else {
                    title_line + subtitle_line
                };
                let title_top = entry_top + ((entry_h - lines) * 0.5).round();

                // The hovered entry gives its right end to the close
                // button; its text stops short of it.
                let mut room = text_right - text_left;
                let button = close_rect(idx, width, top, self.ui_scale);
                if is_hovered && button.width > 0.0 {
                    let icon = self.pt(CLOSE_ICON_PT).round();
                    self.push_icon(
                        Icon::X,
                        button.x + ((button.width - icon) * 0.5).round(),
                        button.y + ((button.height - icon) * 0.5).round(),
                        icon,
                        ui.tab_text,
                        &mut instances,
                    );
                    room = button.x - self.pt(4.0) - text_left;
                }

                // Filled = something is happening or happened; hollow
                // = running, but waiting on you. Idle has no dot; its
                // slot stays, so titles line up.
                let dot = match entry.status {
                    TabStatus::Idle => None,
                    TabStatus::Running => Some((ui.sidebar_running, false)),
                    TabStatus::Waiting => Some((ui.sidebar_running, true)),
                    TabStatus::Finished => Some((ui.sidebar_finished, false)),
                    TabStatus::Failed => Some((ui.sidebar_failed, false)),
                    TabStatus::Bell => Some((ui.sidebar_bell, false)),
                };
                if let Some((color, hollow)) = dot {
                    let size = self.pt(DOT_PT).round();
                    let rect = Rect::new(
                        inset + pad,
                        title_top + ((title_line - size) * 0.5).round(),
                        size,
                        size,
                    );
                    instances.push(if hollow {
                        kit::outlined(
                            rect,
                            size,
                            self.pt(1.5),
                            Color::new(color.r, color.g, color.b, 0.0),
                            color,
                        )
                    } else {
                        kit::rounded(rect, size, color)
                    });
                }

                let title_fg = if is_focused {
                    ui.tab_focused_text
                } else {
                    ui.tab_text
                };
                let weight = if is_focused {
                    UiWeight::Semibold
                } else {
                    UiWeight::Regular
                };
                let room = room.max(0.0);
                let title = self.fit_ui(&entry.title, title_size, weight, room);
                self.push_ui_line(&title, text_left, title_top, title_fg, &mut instances);
                let subtitle = self.fit_ui(&entry.subtitle, subtitle_size, UiWeight::Regular, room);
                self.push_ui_line(
                    &subtitle,
                    text_left,
                    title_top + title_line,
                    ui.input_dim,
                    &mut instances,
                );
            }

            // Hairline between panel and content.
            let line = self.pt(1.0).round().max(1.0);
            instances.push(kit::fill(
                Rect::new(width - line, top, line, (window_h - top).max(0.0)),
                ui.divider,
            ));
        }

        self.sidebar_instances = instances;
        self.rebuild_combined_buffer();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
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
        assert!(close_rect(0, 140.0, 0.0, 2.0).width > 0.0);
    }
}
