//! The history panel: the commands run before, in a band above the
//! input bar, with when each ran. Shown while the arrow keys walk
//! back through history, or a search narrows it; the row stood on is
//! lit.
//!
//! Built from the kit, in two faces at the UI's size: a command is in
//! the code face (the terminal's family, upright: it is read as it
//! was typed); the title, the times and the keys are in the UI font.
//! The terminal's line spacing, weight and slant do not reach it.

use crate::atlas::{Icon, UiWeight};
use crate::renderer::Renderer;
use crate::ui::kit::{self, Band, Canvas, ListRow, Span, measure};
use flux_types::{Node, Rect, num};

pub use crate::ui::kit::keycap::KeyHint;

/// One command in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    /// The command line, as it was run.
    pub command: String,
    /// When it ran, in words ("2 hours ago"); empty if not known.
    pub when: String,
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

/// What of the history panel a point is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryHit {
    /// The panel, but not a command's row.
    Panel,
    /// A command's row, oldest first.
    Row(usize),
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
    let flat: String = command
        .chars()
        .map(|c| if c == '\n' { '↵' } else { c })
        .collect();
    kit::cut_to_cells(&flat, cells)
}

/// Where the panel's parts go, in pixels, and the sizes they are
/// drawn at.
struct Plan {
    /// The whole panel.
    rect: Rect,
    /// The space inside its left and right edges, and what is left
    /// between them.
    pad: f32,
    inner: f32,
    /// The title's row, each command's row and the row of keys.
    title: Band,
    row_h: f32,
    hints: Band,
    /// A row's icon and the gap after it.
    icon: f32,
    icon_gap: f32,
    /// The size of the small text: the title, the times, the keys.
    small: f32,
}

impl Plan {
    /// Lay `panel` out with rows `row_h` pixels tall.
    fn of(canvas: &Canvas<'_>, panel: &HistoryPanel, row_h: f32) -> Self {
        let pad = canvas.px(measure::HISTORY_PAD);
        let title_h = canvas.px(measure::HISTORY_TITLE_ROW);
        let hint_h = canvas.px(measure::HISTORY_HINT_ROW);
        let list_h = row_h * num::f32_from_usize(panel.rows.len());
        let height = title_h + list_h + hint_h;
        let top = (panel.bottom - height).round();
        Self {
            rect: Rect::new(panel.x, top, panel.width, height),
            pad,
            inner: (panel.width - pad * 2.0).max(0.0),
            title: Band::new(top, title_h),
            row_h,
            hints: Band::new(top + title_h + list_h, hint_h),
            icon: canvas.px(measure::CARD_ICON),
            icon_gap: canvas.px(measure::HISTORY_ICON_GAP),
            small: canvas.pt(measure::DETAIL_PT),
        }
    }

    /// The top of the first command's row.
    fn rows_top(&self) -> f32 {
        self.title.top + self.title.height
    }

    /// A line across the panel with its top at `y`.
    const fn rule(&self, y: f32, thick: f32) -> Rect {
        Rect::new(self.rect.x, y, self.rect.width, thick)
    }
}

/// The panel's background, and the line along its top.
fn draw_background(canvas: &mut Canvas<'_>, plan: &Plan) {
    let hair = canvas.hairline();
    canvas.fill(plan.rect, canvas.ui.popup_bg);
    canvas.fill(plan.rule(plan.rect.y, hair), canvas.ui.divider);
}

/// The title, with a line under it.
fn draw_title(canvas: &mut Canvas<'_>, panel: &HistoryPanel, plan: &Plan) {
    let ui = canvas.ui;
    let hair = canvas.hairline();
    let title = canvas.text(&panel.title, plan.small, UiWeight::Semibold, plan.inner);
    canvas.draw(
        &title,
        panel.x + plan.pad,
        plan.title.text_top(plan.small),
        ui.input_dim,
    );
    canvas.fill(plan.rule(plan.rows_top() - hair, hair), ui.divider);
}

/// One command, `row`, the `index`th of the panel: its icon, as
/// much of it as fits, and when it ran where there is room for that
/// too.
fn draw_row(
    canvas: &mut Canvas<'_>,
    panel: &HistoryPanel,
    index: usize,
    row: &HistoryRow,
    plan: &Plan,
) {
    let ui = canvas.ui;
    let band = Band::new(
        plan.rows_top() + num::f32_from_usize(index) * plan.row_h,
        plan.row_h,
    );
    let lit = panel.selected == Some(index);
    let (text, dim) = if lit {
        (ui.popup_selected_text, ui.popup_selected_text)
    } else {
        (ui.input_text, ui.input_dim)
    };
    let inset = (plan.pad * 0.5).round();
    let mark = Rect::new(
        panel.x + inset,
        band.top,
        (panel.width - inset * 2.0).max(0.0),
        plan.row_h,
    );
    let command_x = panel.x + plan.pad + plan.icon + plan.icon_gap;
    let room = panel.x + panel.width - plan.pad - command_x;
    let when = canvas.text(&row.when, plan.small, UiWeight::Regular, room.max(0.0));
    let (cell_w, _) = canvas.code_cell(canvas.pt(measure::LABEL_PT));
    let (cells, timed) = row_room(room, when.width, plan.icon_gap * 2.0, cell_w);
    canvas.list_row(
        band,
        &ListRow {
            mark: lit.then_some(mark),
            icon: Icon::Terminal,
            icon_x: panel.x + plan.pad,
            icon_size: plan.icon,
            icon_color: dim,
            text: &fitted(&row.command, cells),
            text_x: command_x,
            text_color: text,
        },
    );
    if timed {
        canvas.draw(
            &when,
            panel.x + panel.width - plan.pad - when.width,
            band.text_top(plan.small),
            dim,
        );
    }
}

/// The keys, under a line.
fn draw_hints(canvas: &mut Canvas<'_>, panel: &HistoryPanel, plan: &Plan) {
    let hair = canvas.hairline();
    canvas.fill(plan.rule(plan.hints.top, hair), canvas.ui.divider);
    canvas.key_hints(
        &panel.hints,
        plan.hints,
        Span::new(panel.x + plan.pad, panel.x + panel.width - plan.pad),
        plan.inner,
    );
}

impl Renderer {
    /// The panel's heights in pixels: of everything that is not a
    /// command (the title and the line of keys), and of one command's
    /// row. The app gives no more rows than fit above the bar.
    pub fn history_measures(&self) -> (f32, f32) {
        let frame = self.px(measure::HISTORY_TITLE_ROW) + self.px(measure::HISTORY_HINT_ROW);
        (frame, self.history_row_height())
    }

    fn history_row_height(&self) -> f32 {
        kit::list_row_height(self.ui_scale)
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
            let ui = self.ui.clone();
            let mut canvas = self.canvas(&ui, &mut instances);
            let plan = Plan::of(&canvas, panel, row_h);
            draw_background(&mut canvas, &plan);
            draw_title(&mut canvas, panel, &plan);
            for (index, row) in panel.rows.iter().enumerate() {
                draw_row(&mut canvas, panel, index, row, &plan);
            }
            draw_hints(&mut canvas, panel, &plan);
            self.history_rows = Some((plan.rows_top(), row_h, panel.rows.len()));
            self.history_rect = Some(plan.rect);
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

    /// What of the history panel (`x`, `y`), in pixels, is over.
    ///
    /// The panel is the parent and answers [`HistoryHit::Panel`]
    /// where no row is. A row's left and top edges count, and its
    /// right and bottom edges do not. Nothing is there when the
    /// panel is not up.
    #[must_use]
    pub fn history_hit(&self, x: f32, y: f32) -> Option<HistoryHit> {
        let area = self.history_rect?;
        history_tree(area, self.history_rows).hit(x, y).copied()
    }
}

/// The panel as a parent, and each command's row as a child.
///
/// Rows are counted from `rows`: the top of the first, the height
/// of one, and how many. A child sits inside the panel. The first
/// row is the one in front. The panel answers [`HistoryHit::Panel`].
fn history_tree(area: Rect, rows: Option<(f32, f32, usize)>) -> Node<HistoryHit> {
    let mut panel = Node::new(area, Some(HistoryHit::Panel));
    let Some((top, row_h, count)) = rows else {
        return panel;
    };
    let mut index = count;
    while index > 0 {
        index -= 1;
        let y = top + num::f32_from_usize(index) * row_h - area.y;
        panel.push(Node::new(
            Rect::new(0.0, y, area.width, row_h),
            Some(HistoryHit::Row(index)),
        ));
    }
    panel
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

    /// The first row is in front of the panel. Its left and top
    /// edges count. Its bottom edge is the next row, or the panel
    /// when it is the last. Outside the panel, nobody answers.
    #[test]
    fn the_first_row_is_in_front_of_the_panel() {
        let area = Rect::new(10.0, 100.0, 200.0, 300.0);
        let tree = history_tree(area, Some((140.0, 24.0, 2)));
        assert_eq!(
            tree.hit(10.0, 100.0).copied(),
            Some(HistoryHit::Panel),
            "the panel, above the rows"
        );
        assert_eq!(
            tree.hit(10.0, 140.0).copied(),
            Some(HistoryHit::Row(0)),
            "the first row's top-left"
        );
        assert_eq!(
            tree.hit(209.0, 150.0).copied(),
            Some(HistoryHit::Row(0)),
            "inside the first row"
        );
        assert_eq!(
            tree.hit(20.0, 164.0).copied(),
            Some(HistoryHit::Row(1)),
            "the second row's top edge"
        );
        assert_eq!(
            tree.hit(20.0, 188.0).copied(),
            Some(HistoryHit::Panel),
            "the second row's bottom edge"
        );
        assert_eq!(
            tree.hit(210.0, 150.0).copied(),
            None,
            "the panel's right edge"
        );
        assert_eq!(tree.hit(20.0, 99.0).copied(), None, "above the panel");
    }
}
