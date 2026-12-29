use flux_blocks::{Headed, Scrollback};
use flux_math::{PaneHeights, RowsTall};
use flux_paneframe::{BoxRoom, BoxStands};
use flux_screenbuffer::{Screen, ScreenBuffer};

use crate::cuts::Prompt;
use crate::frame::{live_rows, written_rows};
use crate::marks::Marks;

// Whether the box may have its room at the pane's foot, from one prompt
// to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BoxHasRoom {
    // The shell has drawn no prompt. The box is there all the same, for
    // what is typed ahead of that prompt.
    #[default]
    NotYet,
    Yes,
    // What runs has come to more rows than there are above the box. It has
    // the whole pane until the next prompt, whatever it erases.
    Lost,
}

// What a pane's view is laid out by.
#[derive(Clone, Debug)]
pub(crate) struct Laid {
    pub(crate) heights: PaneHeights,
    pub(crate) input_box: Option<BoxRoom>,
    // The prompt's rows are in view only where something is on them. From a
    // prompt's start on, so that none is seen between that and its end.
    pub(crate) at_a_prompt: bool,
}

impl Laid {
    pub(crate) fn of(
        marks: Option<&Marks>,
        heights: PaneHeights,
        screen: &ScreenBuffer,
        scrollback: &Scrollback,
    ) -> Self {
        let input_box = marks.and_then(|marks| room(marks, heights, screen, scrollback));
        let at_a_prompt = input_box.is_some()
            && marks.is_some_and(|marks| marks.prompt().is_drawn_or_being_drawn());
        Self {
            heights,
            input_box,
            at_a_prompt,
        }
    }

    // What is left of the pane for its rows.
    pub(crate) fn room(&self, screen: &ScreenBuffer) -> RowsTall {
        let whole = screen.size().room(self.heights.over);
        self.input_box
            .as_ref()
            .map_or(whole, |room| whole.less(room.tall))
    }

    pub(crate) fn is_open(&self) -> bool {
        self.input_box
            .as_ref()
            .is_some_and(|room| room.stands == BoxStands::Open)
    }
}

// None in a pane with no whole row to spare for its program, and where the
// prompt has gone past the budget: the box has nothing to be headed by, and
// the shell's own rows are as in any terminal.
fn room(
    marks: &Marks,
    heights: PaneHeights,
    screen: &ScreenBuffer,
    scrollback: &Scrollback,
) -> Option<BoxRoom> {
    let has_room = marks.box_has_room() != BoxHasRoom::Lost
        && !heights.input_box.is_none()
        && screen.in_front() == Screen::Main
        && above(heights, screen) >= RowsTall::ROW;
    if !has_room {
        return None;
    }
    let prompt = scrollback.newest_prompt();
    // A prompt that has gone, past the budget, leaves the box nothing to
    // head. Before the first, there is none yet.
    if prompt.is_none() && marks.box_has_room() != BoxHasRoom::NotYet {
        return None;
    }
    // From the first frame until the first prompt is open: a line typed
    // then is the box's, and Enter waits. After that, only an open prompt.
    let first =
        marks.prompts_opened() == 0 && matches!(marks.prompt(), Prompt::Closed | Prompt::Drawing);
    let (stands, grows) = if marks.prompt() == Prompt::Open || first {
        (BoxStands::Open, heights.box_grows)
    } else {
        (BoxStands::Dim, left_of(marks.box_stays(), screen))
    };
    Some(BoxRoom {
        stands,
        tall: heights.input_box.and(grows),
        heads: prompt.map(|prompt| Headed {
            prompt,
            command: None,
        }),
    })
}

// A line that is taken goes from the box to the shell's rows, drawn there a
// moment after. The box gives a row up for each it is drawn on past the
// first, which the column has already: so all above it moves up once, as the
// line is taken, and never back down.
fn left_of(stays: RowsTall, screen: &ScreenBuffer) -> RowsTall {
    if stays.is_none() {
        return stays;
    }
    let live = live_rows(&screen.rows(), screen.cursor());
    let first = screen.prompt_row().unwrap_or(0);
    let past_the_first = live.saturating_sub(first).saturating_sub(1);
    stays.less(RowsTall::of_rows(past_the_first))
}

// A box of one row, whatever is typed in it: a command that runs has no
// other, and is not to lose it for a line that was tall.
fn above(heights: PaneHeights, screen: &ScreenBuffer) -> RowsTall {
    screen.size().room(heights.over).less(heights.input_box)
}

// Looked at after each feed and each new size, and never behind the
// alternate screen, where the main one's rows are not to be had. What was
// written and erased again within one feed is not seen. A flood is told by
// its cursor, and no row is read.
pub(crate) fn needs_all_of(heights: PaneHeights, screen: &ScreenBuffer) -> bool {
    if heights.input_box.is_none() || screen.in_front() == Screen::Alternate {
        return false;
    }
    let fit = above(heights, screen).whole_rows();
    usize::from(screen.cursor().row()) >= fit || written_rows(&screen.rows_from(fit)) > 0
}
