//! The bar along the foot of a working sidebar entry: filled as far
//! as the work has got, or a comet sliding across.

use super::Sweep;
use crate::ui::kit::{Canvas, measure};
use flux_types::{Color, Rect, num};

/// The line a working entry's bar runs along: its left end, its
/// length, the y of its middle line, and how thick the bar is.
pub(super) struct Track {
    pub(super) left: f32,
    pub(super) length: f32,
    pub(super) mid: f32,
    pub(super) thick: f32,
}

/// The bar along the foot of a working entry.
pub(super) fn draw_sweep(canvas: &mut Canvas<'_>, sweep: Sweep, track: &Track) {
    if track.length <= 0.0 {
        return;
    }
    match sweep {
        Sweep::Filled(done) => draw_filled(canvas, done, track),
        Sweep::Sliding(at) => draw_comet(canvas, at, track),
    }
}

/// A bar filled as far as `done` (0 to 1), on a faint line that
/// shows how far there is to go.
fn draw_filled(canvas: &mut Canvas<'_>, done: f32, track: &Track) {
    let color = canvas.ui.sidebar_running;
    let thick = track.thick;
    let y = (track.mid - thick * 0.5).round();
    canvas.rounded(
        Rect::new(track.left, y, track.length, thick),
        thick * 0.5,
        Color::new(color.r, color.g, color.b, measure::SWEEP_TRACK_ALPHA),
    );
    let filled = (track.length * done.clamp(0.0, 1.0)).round();
    if filled > 0.0 {
        canvas.rounded(Rect::new(track.left, y, filled, thick), thick * 0.5, color);
    }
}

/// A comet `at` (0 to 1) of the way through its crossing: it sets
/// off gently, crosses, and settles; its tail thins and fades behind
/// a round head.
fn draw_comet(canvas: &mut Canvas<'_>, at: f32, track: &Track) {
    let color = canvas.ui.sidebar_running;
    let at = at.clamp(0.0, 1.0);
    let eased = at * at * (3.0 - 2.0 * at);
    let piece = track.length * measure::SWEEP_PIECE;
    let head = canvas.px(measure::SWEEP_HEAD);
    let thin = canvas.pt(measure::SWEEP_TAIL_THIN).max(1.0);
    // The head's middle runs from just off the left end to just off
    // the right.
    let front = -head + (track.length + piece + head * 2.0) * eased;
    let steps = measure::SWEEP_TAIL_STEPS;
    let step = piece / num::f32_from_usize(steps);
    for n in 0..steps {
        // 0 at the tail's end, 1 at the head.
        let near = num::f32_from_usize(n + 1) / num::f32_from_usize(steps);
        let from = (front - piece + step * num::f32_from_usize(n)).max(0.0);
        let to = (front - piece + step * num::f32_from_usize(n + 1)).min(track.length);
        if to <= from {
            continue;
        }
        let tall = thin + (track.thick - thin) * near;
        canvas.fill(
            Rect::new(track.left + from, track.mid - tall * 0.5, to - from, tall),
            Color::new(color.r, color.g, color.b, near * near),
        );
    }
    if front > -head * 0.5 && front < track.length + head * 0.5 {
        canvas.rounded(
            Rect::new(
                track.left + front - head * 0.5,
                track.mid - head * 0.5,
                head,
                head,
            ),
            head * 0.5,
            color,
        );
    }
}
