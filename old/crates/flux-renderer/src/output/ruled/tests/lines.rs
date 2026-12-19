//! Box drawing lines: where a line crosses the cell's edge, how thick
//! it is, double lines and dashes.

use super::super::table::{FIRST, LINES, Line, Stroke};
use super::{Run, columns_at, drawn, light_for, nth, rows_at, shapes, spans};

/// The runs an arm of `stroke` paints where it crosses the edge of a
/// cell, across a span of `span` pixels with light lines `light`
/// thick: one band in the middle, or two for a double line with a gap
/// as wide as a stroke. Written out here, not taken from the code.
fn crossing(stroke: Option<Stroke>, span: u32, light: u32) -> Vec<Run> {
    let middle = |thick: u32| (span - thick) / 2;
    match stroke {
        None => Vec::new(),
        Some(Stroke::Light) => vec![[middle(light), middle(light) + light]],
        Some(Stroke::Heavy) => vec![[middle(2 * light), middle(2 * light) + 2 * light]],
        Some(Stroke::Double) => {
            let start = middle(3 * light);
            vec![
                [start, start + light],
                [start + 2 * light, start + 3 * light],
            ]
        }
    }
}

/// What every join paints at each of the four edges of a span: its
/// arm's band (or two), or nothing where it has no arm.
#[track_caller]
fn check_edges(character: char, arms: [Option<Stroke>; 4], span: [u32; 2], light: u32) {
    let [left, right, up, down] = arms;
    let [width, height] = span;
    let shapes = drawn(character, span, light);
    let what = format!("{character} in {width}x{height}, light {light}");
    assert_eq!(
        rows_at(&shapes, 0),
        crossing(left, height, light),
        "{what}: left"
    );
    assert_eq!(
        rows_at(&shapes, width - 1),
        crossing(right, height, light),
        "{what}: right"
    );
    assert_eq!(
        columns_at(&shapes, 0),
        crossing(up, width, light),
        "{what}: top"
    );
    assert_eq!(
        columns_at(&shapes, height - 1),
        crossing(down, width, light),
        "{what}: bottom"
    );
}

/// Every arm of every join crosses its edge on the same band as every
/// other arm of its kind, so `─` meets `┼`, `├`, `┬` and each corner
/// in the next cell, at either width a column of the pane has (a span
/// one pixel wider or not), and the same for the columns of `│`. The
/// band is as thick as the light thickness handed in, at every span:
/// a build that works it out from the span it is given jogs a pixel
/// between a column 11 wide and one 12 wide.
#[test]
fn a_line_meets_the_line_of_the_next_cell() {
    for [width, height] in spans() {
        for light in [light_for(width), 1, 2] {
            // A double line that fills the span reaches an edge it has
            // no arm toward.
            if 3 * light + 2 > width.min(height) {
                continue;
            }
            for (offset, line) in LINES.iter().enumerate() {
                let Line::Join(arms) = *line else {
                    continue;
                };
                let character = nth(FIRST, offset);
                for span in [[width, height], [width + 1, height], [width, height + 1]] {
                    check_edges(character, arms, span, light);
                }
            }
        }
    }
}

/// A double line is two light strokes with a light gap between, all
/// the way along, and its gap is where a light line lies: `═` beside
/// `─`, `║` beside `│`. (A build that draws a double line as one band
/// fails.)
#[test]
fn a_double_line_is_two_strokes_and_a_gap() {
    for [width, height] in spans() {
        for light in 1..=3 {
            if 3 * light > width {
                continue;
            }
            let span = [width, height];
            let double = crossing(Some(Stroke::Double), height, light);
            let gap = vec![[double[0][1], double[1][0]]];
            let (flat, single) = (drawn('═', span, light), drawn('─', span, light));
            for x in 0..width {
                assert_eq!(rows_at(&flat, x), double, "═ in {span:?}, column {x}");
                assert_eq!(rows_at(&single, x), gap, "─ in {span:?}, column {x}");
            }
            let double = crossing(Some(Stroke::Double), width, light);
            let gap = vec![[double[0][1], double[1][0]]];
            let (tall, single) = (drawn('║', span, light), drawn('│', span, light));
            for y in 0..height {
                assert_eq!(columns_at(&tall, y), double, "║ in {span:?}, row {y}");
                assert_eq!(columns_at(&single, y), gap, "│ in {span:?}, row {y}");
            }
        }
    }
}

/// Every dashed line: its character, how many dashes, their weight,
/// and whether it runs across.
const DASHED: [(char, usize, Stroke, bool); 12] = [
    ('┄', 3, Stroke::Light, true),
    ('┅', 3, Stroke::Heavy, true),
    ('┆', 3, Stroke::Light, false),
    ('┇', 3, Stroke::Heavy, false),
    ('┈', 4, Stroke::Light, true),
    ('┉', 4, Stroke::Heavy, true),
    ('┊', 4, Stroke::Light, false),
    ('┋', 4, Stroke::Heavy, false),
    ('╌', 2, Stroke::Light, true),
    ('╍', 2, Stroke::Heavy, true),
    ('╎', 2, Stroke::Light, false),
    ('╏', 2, Stroke::Heavy, false),
];

/// A dashed line is its number of dashes, each a light or heavy band
/// across the cell, apart from each other, with no dash at either end
/// of a span long enough for half a gap there, and never one on the
/// near end. (A build that draws a dashed line as a whole one fails,
/// and so does one that cuts the dashes from the near end.)
#[test]
fn a_dashed_line_is_its_dashes() {
    for [width, height] in spans() {
        let light = light_for(width);
        for (character, dashes, stroke, across) in DASHED {
            let shapes = drawn(character, [width, height], light);
            let (along, wide) = if across {
                (width, height)
            } else {
                (height, width)
            };
            let on = crossing(Some(stroke), wide, light);
            let what = format!("{character} in {width}x{height}");
            let runs: Vec<Run> = if across {
                assert!(
                    shapes.iter().all(|s| vec![[s.top, s.bottom]] == on),
                    "{what}"
                );
                shapes.iter().map(|s| [s.left, s.right]).collect()
            } else {
                assert!(
                    shapes.iter().all(|s| vec![[s.left, s.right]] == on),
                    "{what}"
                );
                shapes.iter().map(|s| [s.top, s.bottom]).collect()
            };
            assert_eq!(runs.len(), dashes, "{what}: {runs:?}");
            let count = u32::try_from(dashes).unwrap();
            // Four dashes and four gaps do not fit in 7 pixels.
            if along >= 2 * count {
                let apart = runs.windows(2).all(|pair| pair[0][1] < pair[1][0]);
                let whole = runs.iter().all(|[start, end]| start < end);
                assert!(apart && whole, "{what}: {runs:?}");
            }
            assert!(runs[0][0] > 0, "{what}: a dash on the near edge: {runs:?}");
            if along >= 4 * count {
                let ends_free = runs[0][0] > 0 && runs[dashes - 1][1] < along;
                assert!(ends_free, "{what}: {runs:?}");
            }
        }
    }
}

/// The runs a dashed line covers along a span of `along` pixels, in
/// order.
fn dash_runs(character: char, across: bool, along: u32) -> Vec<Run> {
    let span = if across { [along, 20] } else { [20, along] };
    let Some(shapes) = shapes(character, span, 2) else {
        panic!("{character} is drawn by rule");
    };
    let mut runs: Vec<Run> = shapes
        .into_iter()
        .flatten()
        .map(|s| {
            if across {
                [s.left, s.right]
            } else {
                [s.top, s.bottom]
            }
        })
        .collect();
    runs.sort_unstable();
    runs
}

/// At every span from one pixel to eighty, no dash starts on the
/// cell's near edge, and a gap of at least a pixel lies between the
/// last dash of a cell and the first of the next, for the next cell
/// as wide as this one and a pixel either way (the two spans the
/// cells of a pane come in). A near tie can give a cell the pixel
/// before its edge; a dash drawn from that edge would cover it and
/// close the gap. (A build that cuts the dashes from the near end
/// starts the first dash on the edge below 4 pixels a dash.)
#[test]
fn a_gap_lies_between_two_cells_dashes() {
    for (character, _, _, across) in DASHED {
        for along in 1..=80 {
            let here = dash_runs(character, across, along);
            let Some(&[first, _]) = here.first() else {
                continue;
            };
            assert!(first > 0, "{character} at {along}: {here:?}");
            let Some(&[_, last]) = here.last() else {
                continue;
            };
            for next in [along - 1, along, along + 1] {
                let Some(&[start, _]) = dash_runs(character, across, next).first() else {
                    continue;
                };
                let gap = along - last + start;
                assert!(gap >= 1, "{character} at {along} then {next}: gap {gap}");
            }
        }
    }
}
