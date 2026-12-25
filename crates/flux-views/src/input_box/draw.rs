use std::ops::Range;

use flux_cells::{Cell, CellColor, Cursor, Row};
use flux_color::Color;
use flux_drawlist::DrawList;
use flux_font::CellSize;
use flux_math::num::floor_u16;
use flux_math::{GridSize, Point, Rect, RowsTall};
use flux_paneframe::{BoxRoom, BoxStands, PaneFrame};

use super::beside::{Ink, offered_cells};
use super::columns_before_the_text;
use super::laid::{Laid, OnARow};
use crate::block_header::BlockHeader;
use crate::constants::{
    COMPOSING_LINE, COMPOSING_MARKED_LINE, INPUT_BOX_GAP, INPUT_BOX_HEAD, INPUT_BOX_HEAD_GAP,
    INPUT_BOX_PADDING, LINE, PROMPT_MARK,
};
use crate::frames::BoxShown;
use crate::hit::Hit;
use crate::pane::PaneView;
use crate::view::{Context, View};

// How tall the box at a pane's foot is while it shows one row, for whoever
// tells a terminal: a line over it and one under it with room inside each, and
// the folder and the branch over the row. `InputBox::fit` says how much more it
// is.
#[must_use]
pub fn input_box_height(cell: CellSize) -> RowsTall {
    RowsTall::new(points_tall(cell) / cell.height)
}

pub(crate) const fn points_tall(cell: CellSize) -> f32 {
    over_the_rows() + cell.height + INPUT_BOX_PADDING + LINE
}

const fn over_the_head() -> f32 {
    INPUT_BOX_GAP + LINE + INPUT_BOX_PADDING
}

const fn over_the_rows() -> f32 {
    over_the_head() + INPUT_BOX_HEAD + INPUT_BOX_HEAD_GAP
}

// The box in the room a pane's frame says there is, which is its bounds: the
// old Flux's, with the folder and the branch in it. It shows as many rows as
// that has room for, whatever it holds, two columns in from the pane's left,
// with the old mark before the text's first.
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
    lines: [Rect; 2],
    head: Rect,
    // The columns before the text, and the text.
    before: Rect,
    rows: Rect,
    cell: CellSize,
    count: u16,
}

impl Layout {
    // The foot of some of the text's columns on a row, so thick.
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
        let cell = context.text.cell(context.terminal.font().size);
        let more = self.room.tall.less(input_box_height(cell)).whole_rows();
        let count = u16::try_from(more).map_or(u16::MAX, |more| more.saturating_add(1));
        let tall = f32::from(count) * cell.height;
        let line = |top| Rect::new(origin.x, top, size.width, LINE);
        let top = origin.y + over_the_rows();
        let before = f32::from(columns_before_the_text(self.columns)) * cell.width;
        let left = origin.x + before;
        Layout {
            lines: [origin.y + INPUT_BOX_GAP, top + tall + INPUT_BOX_PADDING].map(line),
            head: Rect::new(
                origin.x,
                origin.y + over_the_head(),
                size.width,
                INPUT_BOX_HEAD,
            ),
            before: Rect::new(origin.x, top, before, cell.height),
            rows: Rect::new(left, top, size.width - before, tall),
            cell,
            count,
        }
    }

    fn has_keys(self) -> bool {
        self.shown
            .map_or(self.room.stands == BoxStands::Open, |shown| shown.has_keys)
    }

    // As the old Flux's was in every pane but the one typed in.
    fn is_dim(self) -> bool {
        let has_lost_them = self
            .shown
            .map_or(self.room.stands == BoxStands::Dim, |shown| shown.is_dim);
        has_lost_them || !self.typed_at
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
            columns: self.columns - columns_before_the_text(self.columns),
            rows: layout.count,
        };
        let color = self.ink(context.theme.ui.input_text, context);
        let mut rows: Vec<Vec<Cell>> = laid
            .rows
            .iter()
            .map(|row| colored(row.cells(), color))
            .collect();
        for (part, ink) in self.painted(layout) {
            let columns = usize::from(part.columns.start)..usize::from(part.columns.end);
            let row = rows.get_mut(usize::from(part.row));
            if let Some(cells) = row.and_then(|row| row.get_mut(columns)) {
                let own = colored(cells, ink.color(context.theme));
                cells.copy_from_slice(&own);
            }
        }
        if let Some((offered, column, row)) = self.offered(laid, size.columns)
            && let Some(cells) = rows.get_mut(usize::from(row))
        {
            cells.truncate(column.into());
            cells.extend(colored(&offered, context.theme.ui.input_dim));
        }
        let rows = rows.into_iter().map(Row::new).collect();
        let screen = PaneFrame::new(size, rows).with_selected(laid.selected.clone());
        match laid.caret.filter(|_| self.has_keys() && self.typed_at) {
            Some((column, row)) => screen.with_cursor(Cursor::at(column, row)),
            None => screen,
        }
    }

    // Only where a key typed now would go.
    fn painted(self, layout: &Layout) -> Vec<(OnARow, Ink)> {
        let Some(shown) = self.shown.filter(|_| !self.is_dim()) else {
            return Vec::new();
        };
        let parts = shown
            .input_box
            .painted(shown.painted, self.columns, layout.count.into());
        let with_its_ink = |on: OnARow| {
            let ink = shown.painted.get(on.part)?.ink;
            Some((on, ink))
        };
        parts.into_iter().filter_map(with_its_ink).collect()
    }

    // With where the caret is, which it goes on from.
    fn offered(self, laid: &Laid, columns: u16) -> Option<(Vec<Cell>, u16, u16)> {
        let shown = self.shown.filter(|_| self.has_keys() && !self.is_dim())?;
        let (column, row) = laid.caret?;
        let room = usize::from(columns.saturating_sub(column));
        let cells = offered_cells(shown.offered?, room, shown.input_box.cells_of);
        Some((cells, column, row))
    }

    // A line under each part that is there on the disk, as thin as one under a
    // text being composed.
    fn underline(self, layout: &Layout, context: Context<'_>, list: &mut DrawList) {
        for (part, ink) in self.painted(layout) {
            let is_there = self
                .shown
                .and_then(|shown| shown.painted.get(part.part))
                .is_some_and(|painted| painted.is_there);
            if is_there {
                let line = layout.under(part.row, &part.columns, COMPOSING_LINE);
                list.rect(line, ink.color(context.theme));
            }
        }
    }

    // The mark, as a screen of its own.
    fn mark(self, context: Context<'_>) -> PaneFrame {
        let size = GridSize {
            columns: columns_before_the_text(self.columns),
            rows: 1,
        };
        let color = self.ink(context.theme.ui.input_prompt, context);
        let row = colored(&[Cell::new(PROMPT_MARK)], color);
        PaneFrame::new(size, vec![Row::new(row)])
    }

    fn ink(self, color: Color, context: Context<'_>) -> Color {
        if self.is_dim() {
            context.theme.ui.input_dim
        } else {
            color
        }
    }

    // The byte of its text nearest to a point.
    pub(crate) fn byte_at(self, bounds: Rect, at: Point, context: Context<'_>) -> Option<usize> {
        let layout = self.layout(bounds, context);
        let across = ((at.x - layout.rows.origin.x) / layout.cell.width).round();
        let down = ((at.y - layout.rows.origin.y) / layout.cell.height).floor();
        let row = floor_u16(down).min(layout.count.saturating_sub(1));
        let input_box = self.shown?.input_box;
        Some(input_box.byte_at((floor_u16(across), row), self.columns, layout.count.into()))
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

fn colored(cells: &[Cell], color: Color) -> Vec<Cell> {
    let [red, green, blue] = color.to_rgb();
    let ink = CellColor::Rgb { red, green, blue };
    let cells = cells.iter().map(|cell| cell.with_foreground(ink));
    cells.collect()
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
        .draw_words(layout.head, context, list);
        for line in layout.lines {
            list.rect(line, context.theme.ui.input_rule);
        }
        let laid = self.laid(&layout);
        let mut draw_rows = |frame: &PaneFrame, place| {
            PaneView {
                frame,
                typed_at: self.typed_at,
                running_since: None,
                input_box: None,
            }
            .draw(place, context, list);
        };
        if laid.has_the_start && layout.before.size.width > 0.0 {
            draw_rows(&self.mark(context), layout.before);
        }
        draw_rows(&self.screen(&laid, &layout, context), layout.rows);
        self.underline(&layout, context, list);
        draw_composing(&laid, &layout, context, list);
    }

    // A press on it is its pane's.
    fn hit(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Hit> {
        None
    }
}
