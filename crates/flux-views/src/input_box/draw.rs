use std::ops::Range;

use flux_cells::{Cell, CellColor, Cursor, Row};
use flux_drawlist::DrawList;
use flux_font::CellSize;
use flux_math::{GridSize, Point, Rect, RowsTall};
use flux_paneframe::{BoxRoom, BoxStands, PaneFrame};

use super::laid::Laid;
use crate::block_header::BlockHeader;
use crate::constants::{COMPOSING_LINE, COMPOSING_MARKED_LINE, HEADER_HEIGHT, INPUT_BOX_FOOT};
use crate::frames::BoxShown;
use crate::hit::Hit;
use crate::pane::PaneView;
use crate::view::{Context, View};

// How tall the box at a pane's foot is while it shows one row, for whoever
// tells a terminal: a header as above any prompt, the row under it, and a
// little room. `InputBox::fit` says how much more it is.
#[must_use]
pub fn input_box_height(cell: CellSize) -> RowsTall {
    RowsTall::new(points_tall(cell) / cell.height)
}

pub(crate) const fn points_tall(cell: CellSize) -> f32 {
    HEADER_HEIGHT + cell.height + INPUT_BOX_FOOT
}

// The box in the room a pane's frame says there is, which is its bounds. It
// shows as many rows as that has room for, whatever it holds, right under the
// header at the pane's left, as they are among the pane's rows once they have
// run.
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
    rows: Rect,
    cell: CellSize,
    count: u16,
}

impl Layout {
    // The foot of some columns of a row, so thick.
    fn under(&self, row: u16, columns: &Range<u16>, thick: f32) -> Rect {
        let [start, end] =
            [columns.start, columns.end].map(|column| f32::from(column) * self.cell.width);
        let foot = self.rows.origin.y + (f32::from(row) + 1.0) * self.cell.height;
        Rect::new(self.rows.origin.x + start, foot - thick, end - start, thick)
    }
}

impl BoxView<'_> {
    fn layout(self, bounds: Rect, context: Context<'_>) -> Layout {
        let Rect { origin, size } = bounds;
        let header = Rect::new(origin.x, origin.y, size.width, HEADER_HEIGHT);
        let cell = context.text.cell(context.terminal.font().size);
        let more = self.room.tall.less(input_box_height(cell)).whole_rows();
        let count = u16::try_from(more).map_or(u16::MAX, |more| more.saturating_add(1));
        let tall = f32::from(count) * cell.height;
        Layout {
            header,
            rows: Rect::new(origin.x, header.bottom(), size.width, tall),
            cell,
            count,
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

    fn laid(self, layout: &Layout) -> Laid {
        self.shown.map_or_else(Laid::empty, |shown| {
            shown.input_box.laid(self.columns, layout.count.into())
        })
    }

    // As a screen of its rows, so its text, its caret and its wide characters
    // are drawn as any of a terminal's are.
    fn screen(self, laid: &Laid, layout: &Layout, context: Context<'_>) -> PaneFrame {
        let size = GridSize {
            columns: self.columns,
            rows: layout.count,
        };
        let ui = &context.theme.ui;
        let [red, green, blue] = if self.is_dim() {
            ui.input_dim
        } else {
            ui.input_text
        }
        .to_rgb();
        let color = CellColor::Rgb { red, green, blue };
        let colored = |row: &Row| {
            let cells = row.cells().iter().map(|cell| cell.with_foreground(color));
            Row::new(cells.collect::<Vec<Cell>>())
        };
        let screen = PaneFrame::new(size, laid.rows.iter().map(colored).collect());
        match laid.caret.filter(|_| self.has_keys()) {
            Some((column, row)) => screen.with_cursor(Cursor::at(column, row)),
            None => screen,
        }
    }

    // From a byte of its text to the caret, for a menu to stand clear of: the
    // left edge is that byte's, and the rows are all from its own to the
    // caret's.
    pub(crate) fn up_to_the_caret(
        self,
        bounds: Rect,
        at: usize,
        context: Context<'_>,
    ) -> Option<Rect> {
        let layout = self.layout(bounds, context);
        let caret = self.caret_area(bounds, context)?;
        let input_box = self.shown?.input_box;
        let (column, row) = input_box.place_in_view(at, self.columns, layout.count.into());
        let byte = layout.under(row, &(column..column.saturating_add(1)), layout.cell.height);
        let (left, top) = (byte.origin.x, byte.origin.y);
        Some(Rect::new(left, top, byte.size.width, caret.bottom() - top))
    }

    // Where the text being composed is, on every row it is on, or the caret,
    // for the system to keep an input method's list clear of. None without the
    // keys.
    pub(crate) fn caret_area(self, bounds: Rect, context: Context<'_>) -> Option<Rect> {
        if !self.has_keys() {
            return None;
        }
        let layout = self.layout(bounds, context);
        let laid = self.laid(&layout);
        let on = |row, columns: &Range<u16>| layout.under(row, columns, layout.cell.height);
        let composing = laid.composing.iter().map(|part| on(part.row, &part.all));
        composing.reduce(around).or_else(|| {
            let (column, row) = laid.caret?;
            Some(on(row, &(column..column.saturating_add(1))))
        })
    }
}

fn around(one: Rect, other: Rect) -> Rect {
    let left = one.origin.x.min(other.origin.x);
    let top = one.origin.y.min(other.origin.y);
    let right = one.right().max(other.right());
    let bottom = one.bottom().max(other.bottom());
    Rect::new(left, top, right - left, bottom - top)
}

// As a text field has them: a thin line under all of it, and a thicker one
// under the part the method marks.
fn draw_composing(laid: &Laid, layout: &Layout, context: Context<'_>, list: &mut DrawList) {
    let color = context.theme.ui.input_text;
    for part in &laid.composing {
        list.rect(layout.under(part.row, &part.all, COMPOSING_LINE), color);
        if !part.marked.is_empty() {
            let marked = layout.under(part.row, &part.marked, COMPOSING_MARKED_LINE);
            list.rect(marked, color);
        }
    }
}

impl View for BoxView<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let layout = self.layout(bounds, context);
        BlockHeader {
            heads: &self.room.heads,
            since: None,
            is_dim: self.is_dim(),
        }
        .draw(layout.header, context, list);
        let laid = self.laid(&layout);
        PaneView {
            frame: &self.screen(&laid, &layout, context),
            typed_at: self.typed_at,
            running_since: None,
            input_box: None,
        }
        .draw(layout.rows, context, list);
        draw_composing(&laid, &layout, context, list);
    }

    // A press on it is its pane's.
    fn hit(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Hit> {
        None
    }
}
