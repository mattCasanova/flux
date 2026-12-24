use flux_cells::{Cursor, Row};
use flux_drawlist::DrawList;
use flux_font::CellSize;
use flux_math::{GridSize, Point, Rect, RowsTall};
use flux_paneframe::{BoxRoom, BoxStands, PaneFrame};

use crate::block_header::BlockHeader;
use crate::constants::{HEADER_HEIGHT, INPUT_BOX_FOOT};
use crate::hit::Hit;
use crate::pane::PaneView;
use crate::view::{Context, View};

// How tall the box at a pane's foot is, for whoever tells a terminal: a
// header as above any prompt, the line under it, and a little room.
#[must_use]
pub fn input_box_height(cell: CellSize) -> RowsTall {
    RowsTall::new((HEADER_HEIGHT + cell.height + INPUT_BOX_FOOT) / cell.height)
}

// The box a line is typed in, in the room a pane's frame says there is,
// which is its bounds. The line stands right under the header at the pane's
// left, as it does among the pane's rows once it has run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BoxView<'a> {
    pub(crate) room: &'a BoxRoom,
    pub(crate) columns: u16,
    pub(crate) typed_at: bool,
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

    // As a screen of the one row, so its text, its caret and its wide
    // characters are drawn as any of a terminal's are.
    fn line(self) -> PaneFrame {
        let size = GridSize {
            columns: self.columns,
            rows: 1,
        };
        let line = PaneFrame::new(size, vec![Row::default()]);
        match self.room.stands {
            BoxStands::Open => line.with_cursor(Cursor::at(0, 0)),
            BoxStands::Dim => line,
        }
    }
}

impl View for BoxView<'_> {
    fn draw(&self, bounds: Rect, context: Context<'_>, list: &mut DrawList) {
        let Layout { header, line } = Self::layout(bounds, context);
        BlockHeader {
            heads: &self.room.heads,
            since: None,
            is_dim: self.room.stands == BoxStands::Dim,
        }
        .draw(header, context, list);
        PaneView {
            frame: &self.line(),
            typed_at: self.typed_at,
            running_since: None,
        }
        .draw(line, context, list);
    }

    // A press on it is its pane's.
    fn hit(&self, _bounds: Rect, _context: Context<'_>, _at: Point) -> Option<Hit> {
        None
    }
}
