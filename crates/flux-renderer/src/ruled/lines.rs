use std::array;

use flux_math::PixelSize;
use flux_math::num::usize_from_u32;

use super::arcs::arc;
use super::{Part, Parts, band, piece};
use crate::constants::{LIGHT_LINES_TO_A_CELL, LINES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stroke {
    Light,
    Heavy,
    Double,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    Across,
    Down,
}

// Which end of a side of the cell: its left or its top (`Low`), its
// right or its foot (`High`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    Low,
    High,
}

// Left, right, up and down, from the middle of the cell to its edge.
type Arms = [Option<Stroke>; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    Join(Arms),
    Dashed(Way, Stroke, u32),
    // A light corner made round, by the edges it runs to.
    Arc([End; 2]),
    // A diagonal, which no rect of whole pixels is.
    Font,
}

// The parts of box drawing character `index`, counted from the first;
// none for one the font draws.
pub(super) fn line(index: u32, cell: PixelSize) -> Option<Parts> {
    let light = light_thickness(cell.width);
    match *LINES.get(usize_from_u32(index))? {
        Line::Join(arms) => Some(in_order(join(arms, cell, light))),
        Line::Dashed(way, stroke, count) => {
            Some(in_order(dashes(way, stroke.width(light), count, cell)))
        }
        Line::Arc(to) => Some(in_order([arc(to, cell, light)].into_iter())),
        Line::Font => None,
    }
}

// A zone with nothing in it (what is round the middle where no line
// is heavy or double) makes a part with no pixel, and so may a stroke
// in a cell of a few pixels.
fn in_order(parts: impl Iterator<Item = Part>) -> Parts {
    let mut drawn = parts.filter(Part::has_pixels);
    array::from_fn(|_| drawn.next())
}

// To the nearest pixel, and one at least. From the cell's width for
// a line down it and a line across it alike, so both are as thick.
const fn light_thickness(width: u32) -> u32 {
    let pieces = LIGHT_LINES_TO_A_CELL;
    let nearest = width / pieces + width % pieces * 2 / pieces;
    if nearest > 0 { nearest } else { 1 }
}

impl Stroke {
    // A double line's gap is as wide as each of its two strokes.
    const fn width(self, light: u32) -> u32 {
        match self {
            Self::Light => light,
            Self::Heavy => 2 * light,
            Self::Double => 3 * light,
        }
    }

    // Which zones across it a line of this stroke lies on.
    const fn zones(self) -> Zones {
        match self {
            Self::Light => 0b00100,
            Self::Heavy => 0b01110,
            Self::Double => 0b01010,
        }
    }
}

// Dash `i` is the middle half of piece `i`, so half a gap is left at
// either end of the cell. In a cell of fewer pixels than dashes there
// are as many as it has pixels.
fn dashes(way: Way, thick: u32, count: u32, cell: PixelSize) -> impl Iterator<Item = Part> {
    let (along, across) = match way {
        Way::Across => (cell.width, cell.height),
        Way::Down => (cell.height, cell.width),
    };
    let on = band(across, thick);
    let count = count.min(along);
    (0..count).map(move |i| {
        let run = piece(4 * i + 1, 4 * i + 3, 4 * count, along);
        match way {
            Way::Across => Part::solid(run, on),
            Way::Down => Part::solid(on, run),
        }
    })
}

// A side of the cell is cut into five zones by the lines that lie
// across it: what is before them, a first stroke, the middle, a last
// stroke, and what is after. A light line lies on the middle, a heavy
// one on all three (its band holds the light one's), and a double
// line on the first and the last, its gap being where a light line
// lies. A join is then some of 25 zones, and one stroke crossing
// another is a zone inked once. The rects of whole arms, as the old
// Flux drew, lie over each other at every join.
//
//     ┼  . . # . .      ╬  . # . # .    before
//        . . # . .         # # . # #    first
//        # # # # #         . . . . .    middle
//        . . # . .         # # . # #    last
//        . . # . .         . # . # .    after
//
// The zones of `┼` that are first and last have no pixels: no line of
// it is wider than the middle.
const ZONES: usize = 5;
// A bit for each, the lowest the one before the lines.
type Zones = u8;
// How far an arm goes, from its own edge of the cell: over every line
// across it, or to the nearer stroke of a double one.
const OVER_EVERY_LINE: Zones = 0b01111;
const TO_THE_NEARER_STROKE: Zones = 0b00011;

const fn holds(zones: Zones, zone: usize) -> bool {
    (zones >> zone) & 1 == 1
}

// The zones counted from the other end of the side.
const fn mirrored(zones: Zones) -> Zones {
    zones.reverse_bits() >> (8 - ZONES)
}

// Where a span's zones begin and end, `across` being the arms that
// lie across it. With none, an arm along it ends in the middle, as
// far on as it is wide, so `╴` and `╶` make `─`.
fn edges(
    span: u32,
    across: [Option<Stroke>; 2],
    along: [Option<Stroke>; 2],
    light: u32,
) -> [u32; ZONES + 1] {
    let arms = if across == [None, None] {
        along
    } else {
        across
    };
    let widths = arms.into_iter().flatten().map(|stroke| stroke.width(light));
    let [first, last] = band(span, widths.fold(light, u32::max));
    let [start, end] = band(span, light);
    [0, first, start, end, last, span]
}

// The two arms that lie along a side of the cell and the two across
// it, the one toward the side's low end first.
#[derive(Clone, Copy, Debug)]
struct Axis {
    along: [Option<Stroke>; 2],
    across: [Option<Stroke>; 2],
}

impl Axis {
    // The zones along the side that its arms cover in `zone` of the
    // side across it.
    fn covered(self, zone: usize) -> Zones {
        let [low, high] = self.along;
        self.reach(low, high, zone) | mirrored(self.reach(high, low, zone))
    }

    // The zones from an arm's own edge to where it stops. It goes on
    // over all the lines across it, but stops at the nearer stroke of
    // a double line where it would otherwise cross the gap of one
    // that goes on past it: a stroke of a double arm that turns into
    // the arm on its own side (the inner corner of `╔`), and a single
    // arm that ends at a double line running both ways (`╟`).
    fn reach(self, arm: Option<Stroke>, opposite: Option<Stroke>, zone: usize) -> Zones {
        let Some(stroke) = arm.filter(|stroke| holds(stroke.zones(), zone)) else {
            return 0;
        };
        let [before, after] = self.across;
        let stops = match stroke {
            Stroke::Double if zone < ZONES / 2 => before.is_some(),
            Stroke::Double => after.is_some(),
            Stroke::Light | Stroke::Heavy => {
                opposite.is_none() && before.is_some() && after.is_some()
            }
        };
        if stops && self.across.contains(&Some(Stroke::Double)) {
            TO_THE_NEARER_STROKE
        } else {
            OVER_EVERY_LINE
        }
    }
}

// Which columns of zones are inked in each row of them.
fn inked([left, right, up, down]: Arms) -> [Zones; ZONES] {
    let flat = Axis {
        along: [left, right],
        across: [up, down],
    };
    let tall = Axis {
        along: [up, down],
        across: [left, right],
    };
    let columns: [Zones; ZONES] = array::from_fn(|column| tall.covered(column));
    array::from_fn(|row| {
        let downward = (0_usize..)
            .zip(columns)
            .filter(|&(_, rows)| holds(rows, row));
        downward.fold(flat.covered(row), |zones, (column, _)| {
            zones | (1 << column)
        })
    })
}

// Where the run of inked zones that begins at `start` ends; none if
// no run begins there.
fn run_from(zones: Zones, start: usize) -> Option<usize> {
    let begins = holds(zones, start) && (start == 0 || !holds(zones, start - 1));
    begins.then(|| start + usize_from_u32((zones >> start).trailing_ones()))
}

// Each run of a row's inked zones is one part with the same run in
// the rows under it: `│` is one, and `┼` three.
fn join(arms: Arms, cell: PixelSize, light: u32) -> impl Iterator<Item = Part> {
    let [left, right, up, down] = arms;
    let columns = edges(cell.width, [up, down], [left, right], light);
    let rows = edges(cell.height, [left, right], [up, down], light);
    let inked = inked(arms);
    let run = move |row: usize, start| inked.get(row).and_then(|zones| run_from(*zones, start));
    let part = move |row: usize, start: usize| {
        let end = run(row, start)?;
        let goes_on = |other| run(other, start) == Some(end);
        if row.checked_sub(1).is_some_and(goes_on) {
            return None;
        }
        let foot = (row + 1..=ZONES).find(|&under| !goes_on(under))?;
        let across = [*columns.get(start)?, *columns.get(end)?];
        let along = [*rows.get(row)?, *rows.get(foot)?];
        Some(Part::solid(across, along))
    };
    (0..ZONES).flat_map(move |row| (0..ZONES).filter_map(move |start| part(row, start)))
}

#[cfg(test)]
mod tests {
    use flux_math::PixelSize;

    use super::{Line, Stroke, Way, inked, join, light_thickness};
    use crate::constants::{LINES, MOST_RULED_PARTS};
    use crate::ruled::tests::{cell, cells, columns_at, coverage, drawn, rows_at};
    use crate::ruled::{Part, Run};

    fn joins() -> impl Iterator<Item = (char, [Option<Stroke>; 4])> {
        ('\u{2500}'..='\u{257f}')
            .zip(LINES)
            .filter_map(|(character, line)| match line {
                Line::Join(arms) => Some((character, arms)),
                Line::Dashed(..) | Line::Arc(_) | Line::Font => None,
            })
    }

    // The runs an arm covers where it crosses the cell's edge, worked
    // out here and not by the code: `light` pixels for each stroke.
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

    // 17 pixels is the default cell at a scale of 2, and 8 at 1.
    #[test]
    fn a_light_line_is_an_eighth_of_the_cell_to_the_nearest_pixel_and_one_at_least() {
        let thick = [1, 3, 8, 11, 12, 17, 19, 20, 40].map(light_thickness);
        assert_eq!(thick, [1, 1, 1, 1, 2, 2, 2, 3, 5]);
        assert_eq!(light_thickness(u32::MAX), u32::MAX / 8 + 1);
    }

    // Every arm of every join crosses its edge on the band that every
    // other arm of its kind does, and an edge with no arm is clear: so
    // `─` meets `┼`, `├`, `┬` and each corner, and `│` the same.
    #[test]
    fn a_line_meets_the_line_of_the_next_cell() {
        for (character, arms) in joins() {
            let widest = arms
                .into_iter()
                .flatten()
                .map(|stroke| stroke.width(1))
                .max();
            let widest = widest.expect("an arm");
            for cell in cells() {
                let PixelSize { width, height } = cell;
                let light = light_thickness(width);
                // A line with no pixel to spare either side of it is
                // on an edge it has no arm toward.
                if widest * light + 2 > width.min(height) {
                    continue;
                }
                let parts = drawn(character, cell);
                let got = [
                    rows_at(&parts, 0),
                    rows_at(&parts, width - 1),
                    columns_at(&parts, 0),
                    columns_at(&parts, height - 1),
                ];
                let [left, right, up, down] = arms;
                let wanted = [
                    crossing(left, height, light),
                    crossing(right, height, light),
                    crossing(up, width, light),
                    crossing(down, width, light),
                ];
                assert_eq!(got, wanted, "{character} in {cell:?}");
            }
        }
    }

    // All the way along, and a light line lies where its gap is.
    #[test]
    fn a_double_line_is_two_light_strokes_with_a_light_gap() {
        for cell in cells() {
            let PixelSize { width, height } = cell;
            let light = light_thickness(width);
            if 3 * light > width.min(height) {
                continue;
            }
            let across = crossing(Some(Stroke::Double), height, light);
            let (double, single) = (drawn('═', cell), drawn('─', cell));
            for x in 0..width {
                assert_eq!(rows_at(&double, x), across, "═ in {cell:?}");
                assert_eq!(rows_at(&single, x), [[across[0][1], across[1][0]]]);
            }
            let down = crossing(Some(Stroke::Double), width, light);
            let (tall_double, tall_single) = (drawn('║', cell), drawn('│', cell));
            for y in 0..height {
                assert_eq!(columns_at(&tall_double, y), down, "║ in {cell:?}");
                assert_eq!(columns_at(&tall_single, y), [[down[0][1], down[1][0]]]);
            }
        }
    }

    // Apart from each other, and from the dashes of the next cell of
    // the same size, from two pixels a dash on. Under that there is
    // no room for a gap by each.
    #[test]
    fn a_dashed_line_is_its_dashes_with_a_gap_between_every_two() {
        for (character, line) in ('\u{2500}'..).zip(LINES) {
            let Line::Dashed(way, stroke, count) = line else {
                continue;
            };
            for cell in cells() {
                let what = format!("{character} in {cell:?}");
                let light = light_thickness(cell.width);
                let parts = drawn(character, cell);
                let run = |part: &Part| match way {
                    Way::Across => ([part.left, part.right], [part.top, part.bottom]),
                    Way::Down => ([part.top, part.bottom], [part.left, part.right]),
                };
                let (runs, on): (Vec<Run>, Vec<Run>) = parts.iter().map(run).unzip();
                let (along, across) = match way {
                    Way::Across => (cell.width, cell.height),
                    Way::Down => (cell.height, cell.width),
                };
                if stroke.width(light) <= across {
                    let band = crossing(Some(stroke), across, light)[0];
                    assert!(on.iter().all(|on| *on == band), "{what}: {on:?}");
                }
                if along >= 2 * count {
                    assert_eq!(u32::try_from(runs.len()), Ok(count), "{what}");
                    let next = runs[0].map(|edge| edge + along);
                    let all: Vec<Run> = runs.iter().copied().chain([next]).collect();
                    let apart = all.windows(2).all(|two| two[0][1] < two[1][0]);
                    assert!(apart, "{what}: {all:?}");
                }
            }
        }
    }

    // A whole line is one part and a cross three: a screen of borders
    // is a few thousand quads and not tens of thousands.
    #[test]
    fn no_line_has_more_parts_than_a_character_may_and_a_whole_one_has_one() {
        for (character, arms) in joins() {
            for cell in cells() {
                let light = light_thickness(cell.width);
                let count = join(arms, cell, light).filter(Part::has_pixels).count();
                assert!(count <= MOST_RULED_PARTS, "{character}: {count}");
            }
        }
        let count = |character| drawn(character, cell(17, 34)).len();
        assert_eq!(['─', '┃', '═', '┼', '╬'].map(count), [1, 1, 2, 3, 8]);
    }

    #[test]
    fn a_light_cross_is_the_middle_row_and_the_middle_column_of_zones() {
        let cross = [Some(Stroke::Light); 4];
        assert_eq!(inked(cross), [0b00100, 0b00100, 0b11111, 0b00100, 0b00100]);
    }

    // The old Flux's joins, in a cell 7 pixels by 9 with light lines
    // one thick, a word for each row.
    const JOINS: [&str; 22] = [
        "┼ ...#... ...#... ...#... ...#... ####### ...#... ...#... ...#... ...#...",
        "┏ ....... ....... ....... ..##### ..##### ..##... ..##... ..##... ..##...",
        "┍ ....... ....... ....... ...#### ...#### ...#... ...#... ...#... ...#...",
        "╼ ....... ....... ....... ..##### ####### ....... ....... ....... .......",
        "╽ ...#... ...#... ...#... ..##... ..##... ..##... ..##... ..##... ..##...",
        "═ ....... ....... ....... ####### ....... ####### ....... ....... .......",
        "╔ ....... ....... ....... ..##### ..#.... ..#.### ..#.#.. ..#.#.. ..#.#..",
        "╝ ..#.#.. ..#.#.. ..#.#.. ###.#.. ....#.. #####.. ....... ....... .......",
        "╬ ..#.#.. ..#.#.. ..#.#.. ###.### ....... ###.### ..#.#.. ..#.#.. ..#.#..",
        "╠ ..#.#.. ..#.#.. ..#.#.. ..#.### ..#.... ..#.### ..#.#.. ..#.#.. ..#.#..",
        "╦ ....... ....... ....... ####### ....... ###.### ..#.#.. ..#.#.. ..#.#..",
        "╟ ..#.#.. ..#.#.. ..#.#.. ..#.#.. ..#.### ..#.#.. ..#.#.. ..#.#.. ..#.#..",
        "╤ ....... ....... ....... ####### ....... ####### ...#... ...#... ...#...",
        "╫ ..#.#.. ..#.#.. ..#.#.. ..#.#.. ####### ..#.#.. ..#.#.. ..#.#.. ..#.#..",
        "╪ ...#... ...#... ...#... ####### ...#... ####### ...#... ...#... ...#...",
        "╜ ..#.#.. ..#.#.. ..#.#.. ..#.#.. #####.. ....... ....... ....... .......",
        "╴ ....... ....... ....... ....... ####... ....... ....... ....... .......",
        "╃ ..##... ..##... ..##... ####... ####### ...#... ...#... ...#... ...#...",
        "╒ ....... ....... ....... ...#### ...#... ...#### ...#... ...#... ...#...",
        "╓ ....... ....... ....... ....... ..##### ..#.#.. ..#.#.. ..#.#.. ..#.#..",
        "╚ ..#.#.. ..#.#.. ..#.#.. ..#.### ..#.... ..##### ....... ....... .......",
        "┿ ...#... ...#... ...#... ####### ####### ...#... ...#... ...#... ...#...",
    ];

    #[test]
    fn joins_look_as_they_should() {
        for join in JOINS {
            let mut words = join.split_whitespace();
            let character = words.next().and_then(|word| word.chars().next());
            let character = character.expect("a character");
            let size = cell(7, 9);
            let cover = coverage(&drawn(character, size), size);
            let row = |row: &Vec<usize>| -> String {
                row.iter()
                    .map(|&count| if count > 0 { '#' } else { '.' })
                    .collect()
            };
            let got: Vec<String> = cover.iter().map(row).collect();
            let wanted: Vec<&str> = words.collect();
            assert_eq!(got, wanted, "{character}");
        }
    }
}
