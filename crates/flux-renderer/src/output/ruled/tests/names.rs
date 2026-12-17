//! The table held to the Unicode names: every box drawing character
//! and every quadrant, typed here from its name, not from the code.

use super::super::table::{Direction, LINES, Line, Stroke};
use super::{coverage, drawn, nth};

/// U+2500 to U+257F as their names say: the character, then its arms
/// up, right, down and left (`O` none, `L` light, `H` heavy, `D`
/// double, a "single" arm being light). A dashed line is its dashes,
/// its weight and its way (`3L-` light, three dashes, across; `|`
/// down). An arc is marked `arc` and drawn as the corner it bends
/// round. `font` is left to the font.
const NAMES: [&str; 128] = [
    "─ OLOL",
    "━ OHOH",
    "│ LOLO",
    "┃ HOHO",
    "┄ 3L-",
    "┅ 3H-",
    "┆ 3L|",
    "┇ 3H|",
    "┈ 4L-",
    "┉ 4H-",
    "┊ 4L|",
    "┋ 4H|",
    "┌ OLLO",
    "┍ OHLO",
    "┎ OLHO",
    "┏ OHHO",
    "┐ OOLL",
    "┑ OOLH",
    "┒ OOHL",
    "┓ OOHH",
    "└ LLOO",
    "┕ LHOO",
    "┖ HLOO",
    "┗ HHOO",
    "┘ LOOL",
    "┙ LOOH",
    "┚ HOOL",
    "┛ HOOH",
    "├ LLLO",
    "┝ LHLO",
    "┞ HLLO",
    "┟ LLHO",
    "┠ HLHO",
    "┡ HHLO",
    "┢ LHHO",
    "┣ HHHO",
    "┤ LOLL",
    "┥ LOLH",
    "┦ HOLL",
    "┧ LOHL",
    "┨ HOHL",
    "┩ HOLH",
    "┪ LOHH",
    "┫ HOHH",
    "┬ OLLL",
    "┭ OLLH",
    "┮ OHLL",
    "┯ OHLH",
    "┰ OLHL",
    "┱ OLHH",
    "┲ OHHL",
    "┳ OHHH",
    "┴ LLOL",
    "┵ LLOH",
    "┶ LHOL",
    "┷ LHOH",
    "┸ HLOL",
    "┹ HLOH",
    "┺ HHOL",
    "┻ HHOH",
    "┼ LLLL",
    "┽ LLLH",
    "┾ LHLL",
    "┿ LHLH",
    "╀ HLLL",
    "╁ LLHL",
    "╂ HLHL",
    "╃ HLLH",
    "╄ HHLL",
    "╅ LLHH",
    "╆ LHHL",
    "╇ HHLH",
    "╈ LHHH",
    "╉ HLHH",
    "╊ HHHL",
    "╋ HHHH",
    "╌ 2L-",
    "╍ 2H-",
    "╎ 2L|",
    "╏ 2H|",
    "═ ODOD",
    "║ DODO",
    "╒ ODLO",
    "╓ OLDO",
    "╔ ODDO",
    "╕ OOLD",
    "╖ OODL",
    "╗ OODD",
    "╘ LDOO",
    "╙ DLOO",
    "╚ DDOO",
    "╛ LOOD",
    "╜ DOOL",
    "╝ DOOD",
    "╞ LDLO",
    "╟ DLDO",
    "╠ DDDO",
    "╡ LOLD",
    "╢ DODL",
    "╣ DODD",
    "╤ ODLD",
    "╥ OLDL",
    "╦ ODDD",
    "╧ LDOD",
    "╨ DLOL",
    "╩ DDOD",
    "╪ LDLD",
    "╫ DLDL",
    "╬ DDDD",
    "╭ OLLO arc",
    "╮ OOLL arc",
    "╯ LOOL arc",
    "╰ LLOO arc",
    "╱ font",
    "╲ font",
    "╳ font",
    "╴ OOOL",
    "╵ LOOO",
    "╶ OLOO",
    "╷ OOLO",
    "╸ OOOH",
    "╹ HOOO",
    "╺ OHOO",
    "╻ OOHO",
    "╼ OHOL",
    "╽ LOHO",
    "╾ OLOH",
    "╿ HOLO",
];

/// U+2596 to U+259F as their names say: the character, then which of
/// its quadrants it fills (`#`) and leaves (`.`): upper left, upper
/// right, lower left, lower right.
const QUADRANTS: [&str; 10] = [
    "▖ ..#.", "▗ ...#", "▘ #...", "▙ #.##", "▚ #..#", "▛ ###.", "▜ ##.#", "▝ .#..", "▞ .##.",
    "▟ .###",
];

/// The stroke a letter of [`NAMES`] stands for.
fn stroke(letter: char) -> Option<Stroke> {
    match letter {
        'O' => None,
        'L' => Some(Stroke::Light),
        'H' => Some(Stroke::Heavy),
        'D' => Some(Stroke::Double),
        other => panic!("{other:?} is not a stroke"),
    }
}

/// What an entry of [`NAMES`] says the character is.
fn line(spec: &str) -> Line {
    if spec == "font" {
        return Line::Font;
    }
    let letters: Vec<char> = spec.trim_end_matches(" arc").chars().collect();
    if let [count, weight, way] = letters[..] {
        let direction = if way == '-' {
            Direction::Across
        } else {
            Direction::Down
        };
        let Some(dashes) = count.to_digit(10) else {
            panic!("{spec:?} is not a dashed line");
        };
        let Some(weight) = stroke(weight) else {
            panic!("{spec:?} has no weight");
        };
        return Line::Dashed(direction, weight, dashes);
    }
    let [up, right, down, left] = letters[..] else {
        panic!("{spec:?} is not four arms");
    };
    Line::Join([stroke(left), stroke(right), stroke(up), stroke(down)])
}

/// The character and the rest of an entry of a names table.
fn entry(text: &str) -> (char, &str) {
    let Some((character, rest)) = text.split_once(' ') else {
        panic!("{text:?} has no space");
    };
    let mut characters = character.chars();
    let (Some(first), None) = (characters.next(), characters.next()) else {
        panic!("{text:?} does not start with one character");
    };
    (first, rest)
}

/// Every box drawing character is drawn as its Unicode name says:
/// its arms and their weights, its dashes, its arcs as corners, the
/// diagonals left to the font. (A build that swaps `┞` and `┟`, or `╴`
/// and `╶`, or types `━` light, fails here.)
#[test]
fn every_line_is_as_its_name_says() {
    for (offset, text) in NAMES.iter().enumerate() {
        let (character, spec) = entry(text);
        assert_eq!(character, nth(0x2500, offset), "{text}: out of order");
        assert_eq!(LINES[offset], line(spec), "{text}");
    }
}

/// Every quadrant fills exactly the quarters its name says, at an
/// even span, an odd one and the narrowest. (A build that swaps `▚`
/// and `▞` fails here.)
#[test]
fn every_quadrant_is_as_its_name_says() {
    for (offset, text) in QUADRANTS.iter().enumerate() {
        let (character, marks) = entry(text);
        assert_eq!(character, nth(0x2596, offset), "{text}: out of order");
        let filled: Vec<bool> = marks.chars().map(|mark| mark == '#').collect();
        for span in [[16, 32], [9, 17], [7, 14]] {
            let [width, height] = span;
            let cover = coverage(&drawn(character, span, 1), span);
            for (y, row) in (0..height).zip(&cover) {
                for (x, &count) in (0..width).zip(row) {
                    let quarter = usize::from(x >= width / 2) + 2 * usize::from(y >= height / 2);
                    let want = usize::from(filled[quarter]);
                    assert_eq!(count, want, "{text} in {span:?} at ({x}, {y})");
                }
            }
        }
    }
}
