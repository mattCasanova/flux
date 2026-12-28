use flux_drawlist::DrawList;
use flux_math::Rect;
use flux_math::num::{f32_from_f64, f64_from_usize};
use flux_paneframe::{PaneFrame, Through};

use crate::constants::{SCROLL_BAR_INSET, SCROLL_BAR_LEAST, SCROLL_BAR_WIDTH};
use crate::view::Context;

// The old Flux's: a thumb in a faint track down the right edge of a pane's
// rows, there only while its view is scrolled. It says where the view is,
// and no press is its own.
pub(super) fn draw(frame: &PaneFrame, rows: Rect, context: Context<'_>, list: &mut DrawList) {
    let Some(thumb) = thumb(frame, rows) else {
        return;
    };
    let radius = SCROLL_BAR_WIDTH / 2.0;
    list.rounded(track(rows), radius, context.theme.ui.scrollbar_track);
    list.rounded(thumb, radius, context.theme.ui.scrollbar_thumb);
}

fn track(rows: Rect) -> Rect {
    let left = rows.right() - SCROLL_BAR_INSET - SCROLL_BAR_WIDTH;
    Rect::new(left, rows.origin.y, SCROLL_BAR_WIDTH, rows.size.height)
}

// As much of the track as the view's rows are of all the lines, and as far
// down it as the view is on its way to where it rests. None with nothing
// above where it rests: there is nowhere to be scrolled to.
fn thumb(frame: &PaneFrame, rows: Rect) -> Option<Rect> {
    let Through {
        above,
        at_rest,
        lines,
    } = frame.through()?;
    if at_rest == 0 || lines == 0 {
        return None;
    }
    let track = track(rows);
    let share = frame.room_for_rows().get() / f32_from_f64(f64_from_usize(lines));
    let tall = (track.size.height * share)
        .max(SCROLL_BAR_LEAST)
        .min(track.size.height);
    let gone = f32_from_f64(f64_from_usize(above) / f64_from_usize(at_rest));
    let down = (track.size.height - tall) * gone;
    Some(Rect::new(
        track.origin.x,
        track.origin.y + down,
        track.size.width,
        tall,
    ))
}
