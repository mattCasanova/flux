//! The history panel: the commands run before, in a list above the
//! input bar, with when each ran. Shown while the arrow keys walk
//! back through history; the row the walk stands on is lit.
//!
//! Set in the terminal's own font, as the input bar and the
//! completion menu are: these are commands, and they line up.

use crate::core::CellInstance;
use crate::renderer::Renderer;

/// One command in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    pub command: String,
    /// When it ran, in words ("2 hours ago"); empty if not known.
    pub when: String,
}

/// The list, placed by the app: it stands on `bottom` (the top of
/// the pane's input bar), from `x`, `width` pixels wide.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryPanel {
    pub x: f32,
    pub bottom: f32,
    pub width: f32,
    /// The line over the rows: what this is, and what is being
    /// searched for if anything is.
    pub title: String,
    /// Oldest first.
    pub rows: Vec<HistoryRow>,
    /// The lit row, if any row is.
    pub selected: Option<usize>,
    /// The line under the rows: how to move and how to leave.
    pub hint: String,
}

/// Blank columns inside each edge.
const PAD_COLS: usize = 2;

/// The panel's lines that are not commands: the title, a gap, the
/// hint.
pub const HISTORY_FRAME_LINES: usize = 3;

/// The fewest columns of a command worth showing beside its time. In
/// a pane too narrow for that the time is left out.
const LEAST_COMMAND_COLS: usize = 16;

/// Where a row's two parts go in a panel `cols` columns wide: how
/// many columns the command has, and the column its time (`when`
/// columns long) starts at. The time ends at the right edge with two
/// blank columns before it. `None` for the time when it would leave
/// the command fewer than [`LEAST_COMMAND_COLS`]: the command then
/// has the whole row.
fn row_columns(cols: usize, when: usize) -> (usize, Option<usize>) {
    let edge = cols.saturating_sub(PAD_COLS);
    let when_col = edge
        .checked_sub(when)
        .filter(|col| *col >= PAD_COLS + LEAST_COMMAND_COLS + 2);
    let room = when_col
        .map_or(edge, |col| col - 2)
        .saturating_sub(PAD_COLS);
    (room, when_col)
}

impl Renderer {
    /// Show the history panel, or take it down.
    pub fn set_history_panel(&mut self, panel: Option<&HistoryPanel>) {
        if panel.is_none() && self.history_instances.is_empty() {
            return;
        }
        let mut instances = std::mem::take(&mut self.history_instances);
        instances.clear();
        self.history_rows = None;
        if let Some(panel) = panel {
            let cell_w = self.atlas.cell_width;
            let cell_h = self.atlas.cell_height;
            let baseline = self.atlas.baseline_offset;
            let style = self.default_style;
            let ui = self.ui.clone();
            let cols = (panel.width / cell_w) as usize;
            // Title, the rows, a gap, the hint. The app gives no
            // more rows than fit above the bar.
            let lines = panel.rows.len() + HISTORY_FRAME_LINES;
            let height = lines as f32 * cell_h;
            let top = (panel.bottom - height).round();
            let solid = |x: f32, y: f32, w: f32, h: f32, c: flux_types::Color| CellInstance {
                position: [x, y],
                size: [w, h],
                glyph_uv: [0.0, 0.0, 0.0, 0.0],
                fg_color: [c.r, c.g, c.b, c.a],
                bg_color: [c.r, c.g, c.b, c.a],
                shape: [0.0; 4],
            };
            instances.push(solid(panel.x, top, panel.width, height, ui.popup_bg));
            instances.push(solid(panel.x, top, panel.width, 1.0, ui.divider));

            let mut write = |text: &str,
                             col: usize,
                             line: usize,
                             fg: flux_types::Color,
                             bg: flux_types::Color,
                             instances: &mut Vec<CellInstance>| {
                let y = top + line as f32 * cell_h;
                for (i, ch) in text.chars().enumerate() {
                    if col + i >= cols.saturating_sub(PAD_COLS) {
                        break;
                    }
                    if ch != ' ' {
                        let x = panel.x + (col + i) as f32 * cell_w;
                        self.render_glyph(ch, style, x, y, baseline, fg, bg, instances);
                    }
                }
            };
            write(
                &panel.title,
                PAD_COLS,
                0,
                ui.input_dim,
                ui.popup_bg,
                &mut instances,
            );

            for (index, row) in panel.rows.iter().enumerate() {
                let line = index + 1;
                let lit = panel.selected == Some(index);
                let (fg, dim, bg) = if lit {
                    (
                        ui.popup_selected_text,
                        ui.popup_selected_text,
                        ui.popup_selected_bg,
                    )
                } else {
                    (ui.input_text, ui.input_dim, ui.popup_bg)
                };
                if lit {
                    instances.push(solid(
                        panel.x + cell_w,
                        top + line as f32 * cell_h,
                        (panel.width - cell_w * 2.0).max(0.0),
                        cell_h,
                        bg,
                    ));
                }
                // The time ends at the right edge; the command has
                // what is left, and is cut with a mark if it is longer.
                let (room, when_col) = row_columns(cols, row.when.chars().count());
                let command: Vec<char> = row
                    .command
                    .chars()
                    .map(|c| if c == '\n' { '↵' } else { c })
                    .collect();
                let shown: String = if command.len() > room {
                    command
                        .iter()
                        .take(room.saturating_sub(1))
                        .chain(std::iter::once(&'…'))
                        .collect()
                } else {
                    command.into_iter().collect()
                };
                write(&shown, PAD_COLS, line, fg, bg, &mut instances);
                if let Some(when_col) = when_col {
                    write(&row.when, when_col, line, dim, bg, &mut instances);
                }
            }
            write(
                &panel.hint,
                PAD_COLS,
                panel.rows.len() + 2,
                ui.input_dim,
                ui.popup_bg,
                &mut instances,
            );
            self.history_rows = Some((top + cell_h, cell_h, panel.rows.len()));
        }
        self.history_instances = instances;
        self.rebuild_combined_buffer();
    }

    /// Where the panel's rows are on screen: the top of the first,
    /// the height of each, and how many. `None` when it is not shown.
    pub fn history_rows(&self) -> Option<(f32, f32, usize)> {
        self.history_rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_gives_the_time_up_before_the_command() {
        // 80 columns, "3 months ago": the time ends two in from the
        // edge, the command has what is left less a gap of two.
        assert_eq!(row_columns(80, 12), (62, Some(66)));
        // Just room for sixteen columns of command and the time.
        assert_eq!(row_columns(34, 12), (16, Some(20)));
        // One column less: no time, and the command has the row.
        assert_eq!(row_columns(33, 12), (29, None));
        // A row with no time to show.
        assert_eq!(row_columns(33, 0), (27, Some(31)));
        // Too narrow for anything: nothing, and no underflow.
        assert_eq!(row_columns(3, 12), (0, None));
        assert_eq!(row_columns(0, 12), (0, None));
    }
}
