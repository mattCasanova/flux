//! Sidebar — the left tab panel (replaces the top tab bar,
//! sidebar-direction.md). Two-line entries: title, then a dim
//! subtitle (branch · folder). A running-command dot sits before the
//! title; the focused entry gets a highlight and accent text. Drawn
//! with the same instanced rects + atlas glyphs as everything else.

use crate::core::CellInstance;
use crate::renderer::Renderer;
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

/// Vertical padding between the titlebar and the first entry.
pub const SIDEBAR_TOP_PAD: f32 = 8.0;
/// Left text inset, in pixels.
const TEXT_INSET: f32 = 10.0;

/// Where entry `index`'s close button sits: two cells wide on the
/// title line, hugging the panel's right edge. One function decides
/// it for drawing and for click hit-testing, so they cannot disagree.
fn close_rect(index: usize, width: f32, top: f32, entry_h: f32, cell: (f32, f32)) -> Rect {
    let (cell_w, cell_h) = cell;
    let entry_top = top + SIDEBAR_TOP_PAD + index as f32 * entry_h;
    let button_w = cell_w * 2.0;
    Rect::new(
        (width - TEXT_INSET - button_w).max(0.0),
        entry_top + (entry_h * 0.5 - cell_h).max(0.0),
        button_w,
        cell_h,
    )
}

impl Renderer {
    /// The clickable rect of entry `index`'s close button, for a panel
    /// `width` wide starting at `top`. Shown only on the hovered entry.
    pub fn sidebar_close_rect(&self, index: usize, width: f32, top: f32) -> Rect {
        close_rect(
            index,
            width,
            top,
            self.sidebar_entry_height(),
            (self.atlas.cell_width, self.atlas.cell_height),
        )
    }

    /// Height of one sidebar entry in pixels.
    pub fn sidebar_entry_height(&self) -> f32 {
        (self.atlas.cell_height * 2.0 + 10.0).round()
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
        let panel_top = top;
        let cell_w = self.atlas.cell_width;
        let cell_h = self.atlas.cell_height;
        let baseline = self.atlas.baseline_offset;
        let style = self.default_style;
        let window_h = self.gpu.surface_config.height as f32;
        let entry_h = self.sidebar_entry_height();

        let mut instances = std::mem::take(&mut self.sidebar_instances);
        instances.clear();

        if width > 0.0 && !entries.is_empty() {
            let rect = |x: f32, y: f32, w: f32, h: f32, c: Color| CellInstance {
                position: [x, y],
                size: [w, h],
                glyph_uv: [0.0, 0.0, 0.0, 0.0],
                fg_color: [c.r, c.g, c.b, c.a],
                bg_color: [c.r, c.g, c.b, c.a],
                shape: [0.0; 4],
            };

            // Panel background, titlebar to window bottom.
            instances.push(rect(
                0.0,
                top,
                width,
                (window_h - top).max(0.0),
                self.ui.tab_bg,
            ));

            let text_cols = (((width - TEXT_INSET * 2.0) / cell_w) as usize).max(4);
            for (idx, entry) in entries.iter().enumerate() {
                let top = top + SIDEBAR_TOP_PAD + idx as f32 * entry_h;
                if top + entry_h > window_h {
                    break;
                }
                let is_focused = idx == focused;
                let is_hovered = hovered == Some(idx);
                // Hover: the focused color at half strength.
                let hover_bg = Color::new(
                    (self.ui.tab_bg.r + self.ui.tab_focused_bg.r) * 0.5,
                    (self.ui.tab_bg.g + self.ui.tab_focused_bg.g) * 0.5,
                    (self.ui.tab_bg.b + self.ui.tab_focused_bg.b) * 0.5,
                    1.0,
                );
                if is_focused {
                    instances.push(rect(0.0, top, width, entry_h, self.ui.tab_focused_bg));
                    // Accent sliver on the left edge.
                    instances.push(rect(0.0, top, 2.0, entry_h, self.ui.accent));
                } else if is_hovered {
                    instances.push(rect(0.0, top, width, entry_h, hover_bg));
                }

                let title_fg = if is_focused {
                    self.ui.tab_focused_text
                } else {
                    self.ui.tab_text
                };
                let bg = if is_focused {
                    self.ui.tab_focused_bg
                } else if is_hovered {
                    hover_bg
                } else {
                    self.ui.tab_bg
                };
                // The hovered entry gives its last cells to the close
                // button; its text stops short of it.
                let text_cols = if is_hovered {
                    text_cols.saturating_sub(3)
                } else {
                    text_cols
                };
                if is_hovered {
                    let button = close_rect(idx, width, panel_top, entry_h, (cell_w, cell_h));
                    self.render_glyph(
                        '×',
                        style,
                        button.x + cell_w * 0.5,
                        button.y,
                        baseline,
                        self.ui.tab_text,
                        bg,
                        &mut instances,
                    );
                }

                // Line 1: running dot + title. Column 0 is the dot's
                // slot (reserved even when idle), title from column 2.
                let title_y = top + (entry_h * 0.5 - cell_h).max(0.0);
                // Filled = something is happening or happened; hollow
                // = running, but waiting on you.
                let dot = match entry.status {
                    TabStatus::Idle => None,
                    TabStatus::Running => Some(('●', self.ui.sidebar_running)),
                    TabStatus::Waiting => Some(('○', self.ui.sidebar_running)),
                    TabStatus::Finished => Some(('●', self.ui.sidebar_finished)),
                    TabStatus::Failed => Some(('●', self.ui.sidebar_failed)),
                    TabStatus::Bell => Some(('●', self.ui.sidebar_bell)),
                };
                if let Some((glyph, color)) = dot {
                    self.render_glyph(
                        glyph,
                        style,
                        TEXT_INSET,
                        title_y,
                        baseline,
                        color,
                        bg,
                        &mut instances,
                    );
                }
                const TEXT_COL: usize = 2;
                let title_chars = truncated(&entry.title, text_cols.saturating_sub(TEXT_COL));
                for (i, ch) in title_chars.into_iter().enumerate() {
                    if ch == ' ' {
                        continue;
                    }
                    let x = TEXT_INSET + (TEXT_COL + i) as f32 * cell_w;
                    self.render_glyph(
                        ch,
                        style,
                        x,
                        title_y,
                        baseline,
                        title_fg,
                        bg,
                        &mut instances,
                    );
                }

                // Line 2: dim subtitle.
                let sub_y = title_y + cell_h;
                let sub_chars = truncated(&entry.subtitle, text_cols.saturating_sub(TEXT_COL));
                for (i, ch) in sub_chars.into_iter().enumerate() {
                    if ch == ' ' {
                        continue;
                    }
                    let x = TEXT_INSET + (TEXT_COL + i) as f32 * cell_w;
                    self.render_glyph(
                        ch,
                        style,
                        x,
                        sub_y,
                        baseline,
                        self.ui.input_dim,
                        bg,
                        &mut instances,
                    );
                }
            }

            // Hairline between panel and content.
            instances.push(rect(
                width - 1.0,
                top,
                1.0,
                (window_h - top).max(0.0),
                self.ui.divider,
            ));
        }

        self.sidebar_instances = instances;
        self.rebuild_combined_buffer();
    }
}

/// Chars of `text` fitted to `max` columns, ellipsized.
fn truncated(text: &str, max: usize) -> Vec<char> {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        chars
    } else if max == 0 {
        Vec::new()
    } else {
        let mut out: Vec<char> = chars[..max - 1].to_vec();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_button_hugs_the_right_edge_of_its_entry_title_line() {
        // 480px panel below a 68px titlebar; entries 60px tall; 16x28 cells.
        let first = close_rect(0, 480.0, 68.0, 60.0, (16.0, 28.0));
        assert_eq!(first.x + first.width, 480.0 - TEXT_INSET);
        assert_eq!(first.width, 32.0);
        assert_eq!(first.y, 68.0 + SIDEBAR_TOP_PAD + 2.0);
        assert_eq!(first.height, 28.0);

        let third = close_rect(2, 480.0, 68.0, 60.0, (16.0, 28.0));
        assert_eq!(third.y, first.y + 120.0);
        assert_eq!(third.x, first.x);
    }

    #[test]
    fn close_button_stays_on_screen_in_a_very_narrow_panel() {
        let button = close_rect(0, 20.0, 0.0, 60.0, (16.0, 28.0));
        assert_eq!(button.x, 0.0);
    }

    #[test]
    fn truncated_keeps_short_text_and_ellipsizes_long() {
        assert_eq!(truncated("flux", 10), ['f', 'l', 'u', 'x']);
        assert_eq!(truncated("pr-pilates", 5), ['p', 'r', '-', 'p', '…']);
        assert!(truncated("anything", 0).is_empty());
    }
}
