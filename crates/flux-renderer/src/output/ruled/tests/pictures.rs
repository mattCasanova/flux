//! Joins drawn small enough to read: each pixel `#` or `.`.

use super::{coverage, drawn};

/// `character` in a span of `span` pixels, light lines `light` thick:
/// a line of `#` (painted) and `.` for each row.
fn picture(character: char, span: [u32; 2], light: u32) -> String {
    let cover = coverage(&drawn(character, span, light), span);
    let row = |counts: &Vec<usize>| -> String {
        counts
            .iter()
            .map(|&n| if n > 0 { '#' } else { '.' })
            .collect()
    };
    cover.iter().map(row).collect::<Vec<_>>().join("\n")
}

/// How these joins look in a span 7 wide and 9 tall with light lines
/// one pixel thick: a heavy line is two, a double line two strokes of
/// one with a gap of one. Corners are square, the rounded ones too; a
/// heavy and a light line meet square; a double corner has an inner
/// and an outer stroke; a single line stops at the near stroke of a
/// double line that goes on past it, and crosses straight through one
/// it goes on through. Each entry is the character, then its rows.
const JOINS: [&str; 17] = [
    "┼ ...#... ...#... ...#... ...#... ####### ...#... ...#... ...#... ...#...",
    "╭ ....... ....... ....... ....... ...#### ...#... ...#... ...#... ...#...",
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
];

/// Each join in `JOINS` is drawn as its picture there, row by row.
/// (A build that draws every join as its light skeleton, a double
/// line as one band, or a single line across the gap of a double one,
/// fails here.)
#[test]
fn joins_look_as_they_should() {
    for entry in JOINS {
        let mut words = entry.split(' ');
        let character = words.next().unwrap().chars().next().unwrap();
        let want = words.collect::<Vec<_>>().join("\n");
        let got = picture(character, [7, 9], 1);
        assert_eq!(got, want, "{character}:\n{got}\nwanted:\n{want}");
    }
}
