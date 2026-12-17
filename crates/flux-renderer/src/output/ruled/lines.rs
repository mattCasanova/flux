//! Box drawing lines (U+2500 to U+257F): a join of up to four arms
//! from the middle of the cell to its edges, or a dashed line.
//!
//! An arm is one band across the span, or two for a double line, and
//! it runs from its edge of the cell past the middle, far enough to
//! meet the arms across it:
//!
//! - with no arm across it, over the middle band of its own width (so
//!   `╴` and `╶` make `─`, and `╼` has no gap);
//! - across light or heavy arms, over the widest of their bands (a
//!   square corner, a tee, a cross);
//! - across a double line, over both its strokes, or only over the
//!   nearer one where it would otherwise cross the gap of a double
//!   line that goes on past it: one stroke of a double arm stops at
//!   the nearer stroke when the arm across it on that stroke's side
//!   is there (the inner corner of `╔`, the four corners of `╬`), and
//!   a single arm stops there when the double line runs both ways and
//!   the single one does not go on through (`╟`, `╤`).

use super::table::{Direction, LINES, Line, Stroke};
use super::{Run, Shapes, band, piece, solid};
use flux_types::num;

/// The shapes of box drawing character `index` (counted from `─`) in
/// a span of `span` (width, height) pixels, its light lines `light`
/// thick; `None` for a diagonal and past the last.
pub(super) fn line(index: u32, span: [u32; 2], light: u32) -> Option<Shapes> {
    match LINES.get(num::usize_from_u32(index))? {
        Line::Join(arms) => Some(join(*arms, span, light)),
        Line::Dashed(direction, stroke, dashes) => {
            Some(dashed(*direction, width(*stroke, light), *dashes, span))
        }
        Line::Font => None,
    }
}

/// How wide a stroke is across its line, `light` being the light
/// thickness: a double line counts its gap.
const fn width(stroke: Stroke, light: u32) -> u32 {
    match stroke {
        Stroke::Light => light,
        Stroke::Heavy => light * 2,
        Stroke::Double => light * 3,
    }
}

/// The two strokes of a double line that lies on `whole`, each
/// `light` wide: the first at its start, the second at its end.
fn pair(whole: Run, light: u32) -> [Run; 2] {
    let [start, end] = whole;
    [
        [start, (start + light).min(end)],
        [end.saturating_sub(light).max(start), end],
    ]
}

/// A line through the span in `dashes` dashes, `thick` pixels wide:
/// dash `i` covers parts `4i + 1` to `4i + 3` of `4 * dashes`, so
/// each cell holds whole dashes with half a gap at either end. The
/// parts are counted from the span's far end, so the cut's dropped
/// fraction lands at the near end and the first dash never starts on
/// the cell's near edge: drawn from that edge, it would cover the
/// pixel a near tie gives this cell from the one before, and close
/// the gap between the two cells' dashes.
fn dashed(direction: Direction, thick: u32, dashes: u32, span: [u32; 2]) -> Shapes {
    let [width, height] = span;
    let (along, across) = match direction {
        Direction::Across => (width, height),
        Direction::Down => (height, width),
    };
    let on = band(across, thick);
    let parts = dashes * 4;
    std::array::from_fn(|i| {
        let i = num::u32_from_usize(i);
        (i < dashes).then(|| {
            let from_far = 4 * (dashes - i);
            let [near, far] = piece(from_far - 3, from_far - 1, parts, along);
            // Where the floor would put a dash on the near edge (a span
            // of no more than 4/3 of a pixel a dash), it starts a pixel
            // in; a span of one pixel has no room for a dash at all.
            let start = (along - far).max(1).min(along);
            let run = [start, (along - near).max(start + 1).min(along)];
            match direction {
                Direction::Across => solid(run, on),
                Direction::Down => solid(on, run),
            }
        })
    })
}

/// Which end of an axis: the left or the top (`Low`), the right or
/// the bottom (`High`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Low,
    High,
}

impl End {
    /// `low` or `high`, whichever is at this end.
    const fn pick<T: Copy>(self, low: T, high: T) -> T {
        match self {
            Self::Low => low,
            Self::High => high,
        }
    }
}

/// One axis of a join: its two arms (toward its low end first), the
/// two arms across it (toward the low end of the other axis first),
/// the span along it and across it, and the light thickness.
struct Axis {
    arms: [Option<Stroke>; 2],
    cross: [Option<Stroke>; 2],
    along: u32,
    across: u32,
    light: u32,
}

/// One stroke of an arm: its run along the axis, and across it.
type Piece = (Run, Run);

/// A join of arms `[left, right, up, down]`.
fn join(arms: [Option<Stroke>; 4], span: [u32; 2], light: u32) -> Shapes {
    let [left, right, up, down] = arms;
    let [width, height] = span;
    let flat = Axis {
        arms: [left, right],
        cross: [up, down],
        along: width,
        across: height,
        light,
    };
    let tall = Axis {
        arms: [up, down],
        cross: [left, right],
        along: height,
        across: width,
        light,
    };
    let [left_top, left_bottom] = flat.arm(End::Low);
    let [right_top, right_bottom] = flat.arm(End::High);
    let [up_left, up_right] = tall.arm(End::Low);
    let [down_left, down_right] = tall.arm(End::High);
    let across = |piece: Option<Piece>| piece.map(|(along, on)| solid(along, on));
    let downward = |piece: Option<Piece>| piece.map(|(along, on)| solid(on, along));
    [
        across(left_top),
        across(left_bottom),
        across(right_top),
        across(right_bottom),
        downward(up_left),
        downward(up_right),
        downward(down_left),
        downward(down_right),
    ]
}

impl Axis {
    /// The strokes of the arm toward `end`: none, one, or two for a
    /// double line (the first toward the low end of the other axis).
    fn arm(&self, end: End) -> [Option<Piece>; 2] {
        let [low, high] = self.arms;
        let Some(stroke) = end.pick(low, high) else {
            return [None, None];
        };
        let whole = band(self.across, width(stroke, self.light));
        let piece = |faces, on| Some((self.run(end, self.reach(end, stroke, faces)), on));
        match stroke {
            Stroke::Light | Stroke::Heavy => [piece(None, whole), None],
            Stroke::Double => {
                let [first, second] = pair(whole, self.light);
                [piece(Some(End::Low), first), piece(Some(End::High), second)]
            }
        }
    }

    /// The run along the axis of an arm toward `end` that reaches over
    /// `reach`: from its edge of the span to the far side of `reach`.
    const fn run(&self, end: End, reach: Run) -> Run {
        let [start, finish] = reach;
        match end {
            End::Low => [0, finish],
            End::High => [start, self.along],
        }
    }

    /// The run along the axis that a stroke of the arm toward `end`,
    /// drawn as `stroke`, has to reach over to meet the arms across
    /// it. `faces` is the end of the other axis that one stroke of a
    /// double arm is on.
    fn reach(&self, end: End, stroke: Stroke, faces: Option<End>) -> Run {
        if self.cross.contains(&Some(Stroke::Double)) {
            return self.over_double(end, faces);
        }
        let light = self.light;
        let bands = self
            .cross
            .map(|arm| arm.map(|across| band(self.along, width(across, light))));
        match bands {
            [Some([a, b]), Some([c, d])] => [a.min(c), b.max(d)],
            [Some(only), None] | [None, Some(only)] => only,
            [None, None] => band(self.along, width(stroke, light)),
        }
    }

    /// What a stroke of the arm toward `end` reaches over when a double
    /// line lies across it: both strokes of that line, or only the
    /// nearer one where going on would cross the gap of a double line
    /// that goes on past it.
    fn over_double(&self, end: End, faces: Option<End>) -> Run {
        let [low, high] = self.cross;
        let stops = if let Some(side) = faces {
            // One stroke of a double arm turns into the arm across it
            // on its own side: the inner stroke of a corner.
            side.pick(low, high).is_some()
        } else {
            // A single arm that does not go on through a double line
            // that does.
            let [own_low, own_high] = self.arms;
            end.pick(own_high, own_low).is_none() && low.is_some() && high.is_some()
        };
        let whole = band(self.along, width(Stroke::Double, self.light));
        if !stops {
            return whole;
        }
        let [first, second] = pair(whole, self.light);
        end.pick(first, second)
    }
}
