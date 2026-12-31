use std::time::Instant;

use flux_color::Color;
use flux_drawlist::DrawList;
use flux_math::Rect;
use flux_paneframe::Stands;
use flux_theme::Theme;

use crate::constants::{
    BAR_CROSSING, BAR_HEAD, BAR_LIFT, BAR_TAIL, BAR_TAIL_PIECES, BAR_TAIL_THIN, BAR_THICK,
    BAR_TRACK_ALPHA, ROW_PADDING,
};
use crate::row_says::Bar;

// The old Flux's bar along the foot of a tab's row: filled as far as a
// program there says its work has got, on a faint line that shows how far
// there is to go, or a piece that slides across where it says only that it
// is at work. One that has failed is in the color of a command that
// failed, and one paused in the bell's; with no part done named those two
// are whole.
pub(super) fn draw(
    bar: Bar,
    row: Rect,
    may_slide: bool,
    (theme, now): (&Theme, Instant),
    list: &mut DrawList,
) {
    let line = line(row);
    if line.size.width <= 0.0 {
        return;
    }
    let ui = &theme.ui;
    let color = match bar.progress.stands {
        Stands::Going => ui.sidebar_running,
        Stands::Paused => ui.sidebar_bell,
        Stands::Failed => ui.sidebar_failed,
    };
    if !bar.slides() {
        let done = bar
            .progress
            .done
            .map_or(1.0, |done| f32::from(done) / 100.0);
        filled(done.min(1.0), line, color, list);
        return;
    }
    if may_slide {
        let crossed = bar.since.map_or(0.0, |since| crossed(since, now));
        // The head is taller than the line, and leaves it at both ends.
        let grown = (BAR_HEAD - BAR_THICK) / 2.0;
        let room = Rect::new(
            line.origin.x,
            line.origin.y - grown,
            line.size.width,
            BAR_HEAD,
        );
        list.clip(room, |list| slid(crossed, line, color, list));
    }
}

// Between the row's paddings, as its words are.
fn line(row: Rect) -> Rect {
    Rect::new(
        row.origin.x + ROW_PADDING,
        row.bottom() - BAR_LIFT - BAR_THICK,
        2.0_f32.mul_add(-ROW_PADDING, row.size.width),
        BAR_THICK,
    )
}

fn filled(done: f32, line: Rect, color: Color, list: &mut DrawList) {
    let round = BAR_THICK / 2.0;
    list.rounded(line, round, color.with_alpha(color.a * BAR_TRACK_ALPHA));
    let wide = (line.size.width * done).round();
    if wide > 0.0 {
        let Rect { origin, size } = line;
        list.rounded(
            Rect::new(origin.x, origin.y, wide, size.height),
            round,
            color,
        );
    }
}

// How far a bar that slides is through its crossing, from 0 to 1. The
// whole crossings are taken off as a count: as a number of seconds, the
// time since would grow coarse after days.
fn crossed(since: Instant, now: Instant) -> f32 {
    let gone = now.saturating_duration_since(since);
    let whole = gone.as_nanos() / BAR_CROSSING.as_nanos();
    // More of them than a `u32` counts is two centuries of running.
    let Ok(whole) = u32::try_from(whole) else {
        return 0.0;
    };
    let into = gone.saturating_sub(BAR_CROSSING.saturating_mul(whole));
    into.as_secs_f32() / BAR_CROSSING.as_secs_f32()
}

// It sets off gently, crosses and settles, from just off the line's left
// end to just off its right: so one crossing joins the next unseen.
fn slid(crossed: f32, line: Rect, color: Color, list: &mut DrawList) {
    let eased = crossed * crossed * 2.0_f32.mul_add(-crossed, 3.0);
    let long = line.size.width;
    let tail = long * BAR_TAIL;
    let front = 2.0_f32
        .mul_add(BAR_HEAD, long + tail)
        .mul_add(eased, -BAR_HEAD);
    let middle = line.origin.y + BAR_THICK / 2.0;
    let pieces = f32::from(BAR_TAIL_PIECES);
    for piece in 0..BAR_TAIL_PIECES {
        // 0 at the tail's end, 1 at the head.
        let near = f32::from(piece + 1) / pieces;
        let from = (front - tail + tail * f32::from(piece) / pieces).max(0.0);
        let to = (front - tail + tail * near).min(long);
        if to <= from {
            continue;
        }
        let thick = (BAR_THICK - BAR_TAIL_THIN).mul_add(near, BAR_TAIL_THIN);
        let part = Rect::new(line.origin.x + from, middle - thick / 2.0, to - from, thick);
        list.rect(part, color.with_alpha(color.a * near * near));
    }
    let head = Rect::new(
        line.origin.x + front - BAR_HEAD / 2.0,
        middle - BAR_HEAD / 2.0,
        BAR_HEAD,
        BAR_HEAD,
    );
    list.rounded(head, BAR_HEAD / 2.0, color);
}
