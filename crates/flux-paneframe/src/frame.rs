use std::ops::Range;

use flux_blocks::{Blank, BlockId, HiddenBytes, Run, Strip, Stuck, Through};
use flux_cells::{Cursor, Row};
use flux_math::{GridSize, RowPart, RowsDown, RowsTall};

use crate::copy::ClipboardAsk;
use crate::facts::Facts;
use crate::input_box::BoxRoom;
use crate::modes::Modes;
use crate::reply::Reply;

// What a pane shows of its shell at one moment, as plain values: a
// view is handed this and never the shell. The rows are the pane's
// rows in view, top to bottom, and not all of them need be the
// screen's own: where the screen has room, the first are lines kept
// from above it, and a view scrolled back is lines kept and as much
// of the screen as is still in view. The size is the screen's,
// which a row may fall short of where a program wrote no further.
//
// A view between two rows has a part of its first row off its top
// (`scrolled_off`): one scrolled there, or at rest with its foot at the
// foot of a room that is no whole number of rows.
//
// Strips of Flux's own stand among the rows, each above a prompt and
// with what it heads, and take room no program knows of: the rows under
// one lie so much lower. So a view asks where rows lie (`runs`), and a
// strip says so itself.
//
// Where those rows stand on the foot of their room and do not fill it, the
// rest of it is a blank among them, over the first that is no older than
// what a program cleared.
//
// The box a line is typed in has room at the pane's foot, where there is
// one, and the rows end above it: one is cut there as at a pane's foot.
//
// A view scrolled says how far through all there is it stands, and one at
// rest says nothing of it.
//
// The block a person has picked out is said by its prompt's name, where it
// is there still: whoever draws marks it from its strip down.
//
// The cursor is where it is drawn, its row counted from the
// frame's top, where there is one: what shows words of Flux's own
// in a pane (why no shell could be started) has none, and nor has a
// view scrolled to where the cursor's row is not, nor one with the box
// open, which has the caret.
#[derive(Clone, Debug, PartialEq)]
pub struct PaneFrame {
    size: GridSize,
    over: RowPart,
    rows: Vec<Row>,
    cursor: Option<Cursor>,
    scrolled_off: RowPart,
    strips: Vec<Strip>,
    strip_height: RowsTall,
    stuck: Option<Stuck>,
    blank: Option<Blank>,
    through: Option<Through>,
    picked: Option<BlockId>,
    typed: Vec<Range<usize>>,
    selected: Vec<(usize, Range<u16>)>,
    input_box: Option<BoxRoom>,
}

// Rows of a frame with no strip and no blank between them, and where the first has
// its top.
#[derive(Clone, Debug, PartialEq)]
pub struct RowRun {
    pub top: RowsDown,
    pub rows: Range<usize>,
}

impl PaneFrame {
    // With no cursor, none of its first row scrolled off, and laid out in
    // the size's own rows: a frame of a screen says where its cursor is
    // after (`with_cursor`).
    #[must_use]
    pub const fn new(size: GridSize, rows: Vec<Row>) -> Self {
        Self {
            size,
            over: RowPart::NONE,
            rows,
            cursor: None,
            scrolled_off: RowPart::NONE,
            strips: Vec::new(),
            strip_height: RowsTall::NONE,
            stuck: None,
            blank: None,
            through: None,
            picked: None,
            typed: Vec::new(),
            selected: Vec::new(),
            input_box: None,
        }
    }

    #[must_use]
    pub fn with_cursor(self, cursor: Cursor) -> Self {
        Self {
            cursor: Some(cursor),
            ..self
        }
    }

    // Laid out in so much of a row more than the size has.
    #[must_use]
    pub fn with_over(self, over: RowPart) -> Self {
        Self { over, ..self }
    }

    #[must_use]
    pub fn with_scrolled_off(self, part: RowPart) -> Self {
        Self {
            scrolled_off: part,
            ..self
        }
    }

    // Top first, each as tall.
    #[must_use]
    pub fn with_strips(self, strips: Vec<Strip>, height: RowsTall) -> Self {
        Self {
            strips,
            strip_height: height,
            ..self
        }
    }

    // The header that stays at the pane's top, over its rows, while the
    // top is in a block whose own strip is off it.
    #[must_use]
    pub fn with_stuck(self, stuck: Option<Stuck>) -> Self {
        Self { stuck, ..self }
    }

    #[must_use]
    pub const fn stuck(&self) -> Option<&Stuck> {
        self.stuck.as_ref()
    }

    #[must_use]
    pub fn with_blank(self, blank: Option<Blank>) -> Self {
        Self { blank, ..self }
    }

    #[must_use]
    pub const fn blank(&self) -> Option<Blank> {
        self.blank
    }

    #[must_use]
    pub fn with_through(self, through: Option<Through>) -> Self {
        Self { through, ..self }
    }

    #[must_use]
    pub const fn through(&self) -> Option<Through> {
        self.through
    }

    #[must_use]
    pub fn with_picked(self, picked: Option<BlockId>) -> Self {
        Self { picked, ..self }
    }

    #[must_use]
    pub const fn picked(&self) -> Option<BlockId> {
        self.picked
    }

    // Which of its rows are lines typed at a prompt, top first.
    #[must_use]
    pub fn with_typed(self, typed: Vec<Range<usize>>) -> Self {
        Self { typed, ..self }
    }

    // Which columns of which of its rows are selected.
    #[must_use]
    pub fn with_selected(self, selected: Vec<(usize, Range<u16>)>) -> Self {
        Self { selected, ..self }
    }

    #[must_use]
    pub fn with_input_box(self, room: BoxRoom) -> Self {
        Self {
            input_box: Some(room),
            ..self
        }
    }

    #[must_use]
    pub const fn size(&self) -> GridSize {
        self.size
    }

    #[must_use]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    #[must_use]
    pub const fn cursor(&self) -> Option<Cursor> {
        self.cursor
    }

    #[must_use]
    pub fn strips(&self) -> &[Strip] {
        &self.strips
    }

    #[must_use]
    pub const fn strip_height(&self) -> RowsTall {
        self.strip_height
    }

    #[must_use]
    pub fn is_typed(&self, row: usize) -> bool {
        self.typed.iter().any(|rows| rows.contains(&row))
    }

    #[must_use]
    pub fn selected_on(&self, row: usize) -> Option<Range<u16>> {
        let its = self.selected.iter().find(|(on, _)| *on == row)?;
        Some(its.1.clone())
    }

    #[must_use]
    pub fn shows_a_running_command(&self) -> bool {
        let strips = self.strips.iter().map(|strip| &strip.heads);
        strips
            .chain(self.stuck.iter().map(|stuck| &stuck.heads))
            .filter_map(|heads| heads.command.as_ref())
            .any(|command| command.run() == Run::Running)
    }

    #[must_use]
    pub const fn input_box(&self) -> Option<&BoxRoom> {
        self.input_box.as_ref()
    }

    // How much of the pane is its rows', from its top.
    #[must_use]
    pub fn room_for_rows(&self) -> RowsTall {
        let whole = self.size.room(self.over);
        self.input_box
            .as_ref()
            .map_or(whole, |room| whole.less(room.tall))
    }

    // How much of its first row is off the top of the pane. None where
    // a strip is above that row, which says itself how much of it is.
    #[must_use]
    pub const fn scrolled_off(&self) -> RowPart {
        self.scrolled_off
    }

    // Where its rows lie, top first: those with their tops in the
    // pane, whether or not it holds a row there.
    #[must_use]
    pub fn runs(&self) -> Vec<RowRun> {
        let mut runs = Vec::with_capacity(self.strips.len() + 2);
        let mut top = RowsDown::NONE.less(self.scrolled_off.into());
        let mut first = 0;
        for (above_row, foot) in self.between_rows() {
            if above_row > first {
                let rows = first..above_row;
                runs.push(RowRun { top, rows });
            }
            top = foot;
            first = above_row;
        }
        let last = top.rows_above(self.room_for_rows().into());
        if last > 0 {
            let rows = first..first + last;
            runs.push(RowRun { top, rows });
        }
        runs
    }

    // The foot of each thing that stands above one of its rows, top first.
    fn between_rows(&self) -> Vec<(usize, RowsDown)> {
        let tall = self.strip_height.into();
        let strips = self.strips.iter();
        let mut feet: Vec<_> = strips
            .map(|strip| (strip.above_row, strip.top.and(tall)))
            .collect();
        if let Some(Blank { above_row, foot }) = self.blank {
            let at = feet.partition_point(|(above, _)| *above < above_row);
            feet.insert(at, (above_row, foot));
        }
        feet
    }
}

// What one ask of a shell gives back. It is one value, and not a
// frame alone, because what happened in the shell since the last ask
// will come with the frame: both are read under one hold of the
// shell's lock, so a frame never shows a command's rows before its
// start is known. There is no frame where the screen shows what the
// last frame given did, so a shell with nothing new copies nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Latest {
    pub frame: Option<PaneFrame>,
    // Whether the shell has ended: true at the take after its end
    // and at every take after that one. Its last frame stands.
    pub ended: bool,
    // What its program has asked for, as it stands at this take:
    // said at every take, with a frame or with none, as a program
    // can ask for a thing and draw nothing.
    pub modes: Modes,
    // What the shell's marks tell of it, at every take too.
    pub facts: Facts,
    // Each is given once, at the first take after it came, and in the
    // order they came: more than one may come between two takes.
    pub replies: Vec<Reply>,
    // Each command its shell said it started, by its line, once and in the
    // same way. The one that runs is among the facts too, but one that ended
    // between two takes is here alone. One whose line was not said is not.
    pub started: Vec<HiddenBytes>,
    // Every name its shell can run, with a blank between two, at the first take
    // after it has said them, which it does as they change.
    pub names: Option<HiddenBytes>,
    // What programs asked of the clipboard, each once and oldest first.
    pub copies: Vec<ClipboardAsk>,
}
