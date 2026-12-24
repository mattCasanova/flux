use flux_cells::{Cell, CellColor, Cursor, Row};
use flux_drawlist::DrawList;
use flux_font::CellSize;
use flux_math::{GridSize, Point, Rect, RowsTall};
use flux_paneframe::{BoxRoom, BoxStands, PaneFrame};

use super::laid::{Composed, Laid, laid};
use crate::block_header::BlockHeader;
use crate::constants::{COMPOSING_LINE, COMPOSING_MARKED_LINE, HEADER_HEIGHT, INPUT_BOX_FOOT};
use crate::frames::BoxShown;
use crate::hit::Hit;
use crate::pane::PaneView;
use crate::view::{Context, View};

// How tall the box at a pane's foot is, for whoever tells a terminal: a
// header as above any prompt, the line under it, and a little room.
#[must_use]
pub fn input_box_height(cell: CellSize) -> RowsTall {
    RowsTall::new(points_tall(cell) / cell.height)
}

pub(crate) const fn points_tall(cell: CellSize) -> f32 {
    HEADER_HEIGHT + cell.height + INPUT_BOX_FOOT
}

// The box in the room a pane's frame says there is, which is its bounds. The
// line stands right under the header at the pane's left, as it does among
// the pane's rows once it has run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BoxView<'a> {
    pub(crate) room: &'a BoxRoom,
    pub(crate) columns: u16,
    pub(crate) typed_at: bool,
    // None where whoever has the frames has no text for it: it is empty.
    pub(crate) shown: Option<BoxShown<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    header: Rect,
    line: Rect,
}

impl BoxView<'_> {
    fn layout(bounds: Rect, context: Context<'_>) -> Layout {
        let Rect { origin, size } = bounds;
        let header = Rect::new(origin.x, origin.y, size.width, HEADER_HEIGHT);
        let tall = context.text.cell(context.terminal.font().size).height;
        Layout {
            header,
            line: Rect::new(origin.x, header.bottom(), size.width, tall),
        }
    }

    fn has_keys(self) -> bool {
        self.shown
            .map_or(self.room.stands == BoxStands::Open, |shown| shown.has_keys)
    }

    fn is_dim(self) -> bool {
        self.shown
            .map_or(self.room.stands == BoxStands::Dim, |shown| shown.is_dim)
    }

    fn laid(self) -> Laid {
        self.shown.map_or(
            Laid {
                cells: Vec::new(),
                caret: Some(0),
                composing: None,
            },
            |shown| laid(shown.input_box, self.columns),
        )
    }

    // As a screen of the one row, so its text, its caret and its wide
    // characters are drawn as any of a terminal's are.
    fn line(self, laid: &Laid, context: Context<'_>) -> PaneFrame {
        let size = GridSize {
            columns: self.columns,
            rows: 1,
        };
        let ui = &context.theme.ui;
        let [red, green, blue] = if self.is_dim() {
            ui.input_dim
        } else {
            ui.input_text
        }
        .to_rgb();
        let color = CellColor::Rgb { red, green, blue };
        let cells: Vec<Cell> = laid
            .cells
            .iter()
            .map(|cell| cell.with_foreground(color))
            .collect();
        let line = PaneFrame::new(size, vec![Row::new(cells)]);
        match laid.caret.filter(|_| self.has_keys()) {
            Some(column) => line.with_cursor(Cursor::at(column, 0)),
            None => line,
        }
    }

    // Where the text being composed is, or the caret, for the system to keep
    // an input method's list clear of. None without the keys.
    pub(crate) fn caret_area(self, bounds: Rect, context: Context<'_>) -> Option<Rect> {
        if !self.has_keys() {
            return None;
        }
        let laid = self.laid();
        let columns = match (laid.composing, laid.caret) {
            (Some(composing), _) => composing.all,
            (None, caret) => caret.map(|caret| caret..caret.saturating_add(1))?,
        };
        let line = Self::layout(bounds, context).line;
        Some(under(line, &columns, line.size.height, context))
    }
}

// The foot of some columns of the line, so thick.
fn under(line: Rect, columns: &std::ops::Range<u16>, thick: f32, context: Context<'_>) -> Rect {
    let wide = context.text.cell(context.terminal.font().size).width;
    let [start, end] = [columns.start, columns.end].map(|column| f32::from(column) * wide);
    Rect::new(
        line.origin.x + start,
        line.bottom() - thick,
        end - start,
        thick,
    )
}

// As a text field has them: a thin line under all of it, and a thicker one
// under the part the method marks.
fn draw_composing(line: Rect, composing: &Composed, context: Context<'_>, list: &mut DrawList) {
    let color = context.theme.ui.input_text;
    list.rect(under(line, &composing.all, COMPOSING_LINE, context), color);
    if !composing.marked.is_empty() {
        let marked = under(line, &composing.marked, COMPOSING_MARKED_LINE, context);
        list.rect(marked, color);
    }
}

impl View for BoxView<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let Layout { header, line } = Self::layout(bounds, context);
        BlockHeader {
            heads: &self.room.heads,
            since: None,
            is_dim: self.is_dim(),
        }
        .draw(header, context, list);
        let laid = self.laid();
        PaneView {
            frame: &self.line(&laid, context),
            typed_at: self.typed_at,
            running_since: None,
            input_box: None,
        }
        .draw(line, context, list);
        if let Some(composing) = &laid.composing {
            draw_composing(line, composing, context, list);
        }
    }

    // A press on it is its pane's.
    fn hit(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Hit> {
        None
    }
}
