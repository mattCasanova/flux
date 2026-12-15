//! The history panel: the commands run before, in a band above the
//! input bar, with when each ran. Shown while the arrow keys walk
//! back through history, or a search narrows it; the row stood on is
//! lit.
//!
//! Built from the kit, in two fonts: a command is in the terminal's
//! own (it is read as it was typed, and lines up with the input box
//! under it); the title, the times and the keys are in the UI font.

use crate::atlas::{Icon, UiWeight, ui_line_height};
use crate::renderer::Renderer;
use crate::ui::kit::{Canvas, measure};
use flux_types::{Rect, num};

/// One command in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    /// The command line, as it was run.
    pub command: String,
    /// When it ran, in words ("2 hours ago"); empty if not known.
    pub when: String,
}

/// What some keys do, for the line under the rows: the keys, each
/// drawn as a key cap, and the words after them ("to navigate").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyHint {
    /// The keys, each drawn as its own key cap.
    pub keys: Vec<String>,
    /// The words after the keys: what they do ("to navigate").
    pub does: String,
}

/// The list, placed by the app: it stands on `bottom` (the top of
/// the pane's input bar), from `x`, `width` pixels wide.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryPanel {
    /// Left edge of the panel, in pixels.
    pub x: f32,
    /// The y the panel stands on, in pixels: the top of the pane's
    /// input bar.
    pub bottom: f32,
    /// Width of the panel, in pixels.
    pub width: f32,
    /// The line over the rows: what this is, and what is being
    /// searched for if anything is.
    pub title: String,
    /// Oldest first. No more than fit: see
    /// [`Renderer::history_measures`].
    pub rows: Vec<HistoryRow>,
    /// The lit row, if any row is.
    pub selected: Option<usize>,
    /// The line under the rows: how to move and how to leave.
    pub hints: Vec<KeyHint>,
}

/// How many cells of a command fit in a row, and whether its time is
/// shown. The row has `room` pixels between the command's left edge
/// and the panel's right padding; the time is `when` pixels wide and
/// keeps `gap` clear before it. A row too narrow for
/// [`measure::HISTORY_LEAST_COMMAND`] cells beside the time gives
/// the time up, and the command has the row.
fn row_room(room: f32, when: f32, gap: f32, cell_w: f32) -> (usize, bool) {
    if cell_w.is_nan() || cell_w <= 0.0 {
        return (0, false);
    }
    let cells = |pixels: f32| num::usize_from_f32((pixels.max(0.0) / cell_w).floor());
    let beside = cells(room - when - gap);
    if when > 0.0 && beside >= measure::HISTORY_LEAST_COMMAND {
        (beside, true)
    } else {
        (cells(room), false)
    }
}

/// `command` in at most `cells` characters, on one line: a line
/// break is shown as `↵`, and a cut is marked.
fn fitted(command: &str, cells: usize) -> String {
    let flat = command.chars().map(|c| if c == '\n' { '↵' } else { c });
    if command.chars().count() <= cells {
        flat.collect()
    } else if cells == 0 {
        String::new()
    } else {
        flat.take(cells - 1).chain(std::iter::once('…')).collect()
    }
}

impl Renderer {
    /// The panel's heights in pixels: of everything that is not a
    /// command (the title and the line of keys), and of one command's
    /// row. The app gives no more rows than fit above the bar.
    pub fn history_measures(&self) -> (f32, f32) {
        let frame = self.pt(measure::HISTORY_TITLE_ROW).round()
            + self.pt(measure::HISTORY_HINT_ROW).round();
        (frame, self.history_row_height())
    }

    fn history_row_height(&self) -> f32 {
        (self.atlas.cell_height + self.pt(measure::HISTORY_ROW_PAD))
            .max(self.pt(measure::HISTORY_ROW_LEAST))
            .round()
    }

    /// Show the history panel, or take it down.
    pub fn set_history_panel(&mut self, panel: Option<&HistoryPanel>) {
        if panel.is_none() && self.history_instances.is_empty() {
            return;
        }
        let mut instances = std::mem::take(&mut self.history_instances);
        instances.clear();
        self.history_rows = None;
        self.history_rect = None;
        if let Some(panel) = panel {
            let row_h = self.history_row_height();
            let style = self.default_style;
            let ui = self.ui.clone();
            let mut canvas = Canvas::new(
                &mut self.atlas,
                &self.gpu.queue,
                self.ui_scale,
                &ui,
                &mut instances,
            );
            let (cell_w, cell_h) = canvas.cell();
            let pad = canvas.pt(measure::HISTORY_PAD).round();
            let title_h = canvas.pt(measure::HISTORY_TITLE_ROW).round();
            let hint_h = canvas.pt(measure::HISTORY_HINT_ROW).round();
            let icon = canvas.pt(measure::CARD_ICON).round();
            let icon_gap = canvas.pt(measure::HISTORY_ICON_GAP).round();
            let hair = canvas.pt(measure::HAIRLINE).round().max(1.0);
            let small = canvas.pt(measure::DETAIL_PT);
            let small_line = ui_line_height(small);
            let height = title_h + row_h * num::f32_from_usize(panel.rows.len()) + hint_h;
            let top = (panel.bottom - height).round();
            let rect = Rect::new(panel.x, top, panel.width, height);
            let inner = (panel.width - pad * 2.0).max(0.0);

            canvas.fill(rect, ui.popup_bg);
            canvas.fill(Rect::new(panel.x, top, panel.width, hair), ui.divider);

            // The title, and a line under it.
            let title = canvas.text(&panel.title, small, UiWeight::Semibold, inner);
            canvas.draw(
                &title,
                panel.x + pad,
                top + ((title_h - small_line) * 0.5).round(),
                ui.input_dim,
            );
            canvas.fill(
                Rect::new(panel.x, top + title_h - hair, panel.width, hair),
                ui.divider,
            );

            let rows_top = top + title_h;
            let command_x = panel.x + pad + icon + icon_gap;
            let room = panel.x + panel.width - pad - command_x;
            for (index, row) in panel.rows.iter().enumerate() {
                let y = rows_top + num::f32_from_usize(index) * row_h;
                let lit = panel.selected == Some(index);
                let (text, dim) = if lit {
                    (ui.popup_selected_text, ui.popup_selected_text)
                } else {
                    (ui.input_text, ui.input_dim)
                };
                if lit {
                    let inset = (pad * 0.5).round();
                    canvas.row_mark(
                        Rect::new(
                            panel.x + inset,
                            y,
                            (panel.width - inset * 2.0).max(0.0),
                            row_h,
                        ),
                        ui.popup_selected_bg,
                    );
                }
                canvas.icon(
                    Icon::Terminal,
                    panel.x + pad,
                    y + ((row_h - icon) * 0.5).round(),
                    icon,
                    dim,
                );
                let when = canvas.text(&row.when, small, UiWeight::Regular, room.max(0.0));
                let (cells, timed) = row_room(room, when.width, icon_gap * 2.0, cell_w);
                canvas.mono(
                    &fitted(&row.command, cells),
                    style,
                    command_x,
                    y + ((row_h - cell_h) * 0.5).round(),
                    text,
                );
                if timed {
                    canvas.draw(
                        &when,
                        panel.x + panel.width - pad - when.width,
                        y + ((row_h - small_line) * 0.5).round(),
                        dim,
                    );
                }
            }

            // The keys, under a line.
            let hints_top = rows_top + row_h * num::f32_from_usize(panel.rows.len());
            canvas.fill(Rect::new(panel.x, hints_top, panel.width, hair), ui.divider);
            let cap_h = canvas.pt(measure::KEYCAP_HEIGHT).round();
            let cap_pad = canvas.pt(measure::KEYCAP_PAD).round();
            let cap_gap = canvas.pt(measure::KEYCAP_GAP).round();
            let cap_radius = canvas.pt(measure::KEYCAP_RADIUS);
            let hint_gap = canvas.pt(measure::HISTORY_HINT_GAP).round();
            let cap_y = hints_top + ((hint_h - cap_h) * 0.5).round();
            let text_y = hints_top + ((hint_h - small_line) * 0.5).round();
            let right = panel.x + panel.width - pad;
            let mut x = panel.x + pad;
            'hints: for hint in &panel.hints {
                // A hint is drawn whole or not at all.
                let keys: Vec<_> = hint
                    .keys
                    .iter()
                    .map(|key| canvas.text(key, small, UiWeight::Regular, inner))
                    .collect();
                let does = canvas.text(&hint.does, small, UiWeight::Regular, inner);
                let wide: f32 = keys
                    .iter()
                    .map(|key| key.width.max(cap_h - cap_pad * 2.0) + cap_pad * 2.0 + cap_gap)
                    .sum::<f32>()
                    + does.width;
                if x + wide > right {
                    break 'hints;
                }
                for key in &keys {
                    let cap_w = (key.width.max(cap_h - cap_pad * 2.0) + cap_pad * 2.0).round();
                    canvas.rounded(
                        Rect::new(x, cap_y, cap_w, cap_h),
                        cap_radius,
                        ui.tab_focused_bg,
                    );
                    canvas.draw(
                        key,
                        x + ((cap_w - key.width) * 0.5).round(),
                        cap_y + ((cap_h - small_line) * 0.5).round(),
                        ui.tab_text,
                    );
                    x += cap_w + cap_gap;
                }
                canvas.draw(&does, x, text_y, ui.input_dim);
                x += does.width + hint_gap;
            }

            self.history_rows = Some((rows_top, row_h, panel.rows.len()));
            self.history_rect = Some(rect);
        }
        self.history_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Where the panel's rows are on screen: the top of the first,
    /// the height of each, and how many. `None` when it is not shown.
    pub const fn history_rows(&self) -> Option<(f32, f32, usize)> {
        self.history_rows
    }

    /// The whole panel's place on screen, if it is shown.
    pub const fn history_panel_rect(&self) -> Option<Rect> {
        self.history_rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_gives_the_time_up_before_the_command() {
        let least = num::f32_from_usize(measure::HISTORY_LEAST_COMMAND);
        // Cells of 10 pixels; a time 90 wide with 20 clear before it.
        assert_eq!(row_room(800.0, 90.0, 20.0, 10.0), (69, true));
        // Just room for the least of a command beside the time.
        assert_eq!(
            row_room(least * 10.0 + 110.0, 90.0, 20.0, 10.0),
            (measure::HISTORY_LEAST_COMMAND, true)
        );
        // A pixel less: no time, and the command has the row.
        let (cells, timed) = row_room(least * 10.0 + 109.0, 90.0, 20.0, 10.0);
        assert!(!timed);
        assert_eq!(cells, measure::HISTORY_LEAST_COMMAND + 10);
        // A row with no time to show has the whole row.
        assert_eq!(row_room(300.0, 0.0, 20.0, 10.0), (30, false));
        // Too narrow for anything, and a font not yet measured.
        assert_eq!(row_room(-5.0, 90.0, 20.0, 10.0), (0, false));
        assert_eq!(row_room(300.0, 90.0, 20.0, 0.0), (0, false));
    }

    #[test]
    fn a_command_is_cut_to_its_cells_on_one_line() {
        assert_eq!(fitted("git pull", 20), "git pull");
        assert_eq!(fitted("git pull", 8), "git pull");
        assert_eq!(fitted("git pull", 5), "git …");
        assert_eq!(fitted("for f\ndo", 20), "for f↵do");
        assert_eq!(fitted("git pull", 1), "…");
        assert_eq!(fitted("git pull", 0), "");
    }
}
