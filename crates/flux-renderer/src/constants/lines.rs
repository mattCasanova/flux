use crate::ruled::{End, Line, Stroke, Way};

// The first box drawing character, `─`. The 128 from it (U+2500 to
// U+257F) end where the block elements begin, so a letter is told
// from both by this one number.
pub(crate) const FIRST_LINE: u32 = 0x2500;
// The old Flux's: a light line is one of this many equal pieces of
// its cell's width thick, whichever way it runs.
pub(crate) const LIGHT_LINES_TO_A_CELL: u32 = 8;
const O: Option<Stroke> = None;
const L: Option<Stroke> = Some(Stroke::Light);
const H: Option<Stroke> = Some(Stroke::Heavy);
const D: Option<Stroke> = Some(Stroke::Double);
const ACROSS: Way = Way::Across;
const DOWN: Way = Way::Down;
const LOW: End = End::Low;
const HIGH: End = End::High;

const fn j(
    left: Option<Stroke>,
    right: Option<Stroke>,
    up: Option<Stroke>,
    down: Option<Stroke>,
) -> Line {
    Line::Join([left, right, up, down])
}

// The old Flux's: every box drawing character in order from `─`,
// with its Unicode name, which says its arms. "Single" is light.
pub(crate) const LINES: [Line; 128] = [
    j(L, L, O, O),                          // ─ light horizontal
    j(H, H, O, O),                          // ━ heavy horizontal
    j(O, O, L, L),                          // │ light vertical
    j(O, O, H, H),                          // ┃ heavy vertical
    Line::Dashed(ACROSS, Stroke::Light, 3), // ┄ light triple dash horizontal
    Line::Dashed(ACROSS, Stroke::Heavy, 3), // ┅ heavy triple dash horizontal
    Line::Dashed(DOWN, Stroke::Light, 3),   // ┆ light triple dash vertical
    Line::Dashed(DOWN, Stroke::Heavy, 3),   // ┇ heavy triple dash vertical
    Line::Dashed(ACROSS, Stroke::Light, 4), // ┈ light quadruple dash horizontal
    Line::Dashed(ACROSS, Stroke::Heavy, 4), // ┉ heavy quadruple dash horizontal
    Line::Dashed(DOWN, Stroke::Light, 4),   // ┊ light quadruple dash vertical
    Line::Dashed(DOWN, Stroke::Heavy, 4),   // ┋ heavy quadruple dash vertical
    j(O, L, O, L),                          // ┌ light down and right
    j(O, H, O, L),                          // ┍ down light and right heavy
    j(O, L, O, H),                          // ┎ down heavy and right light
    j(O, H, O, H),                          // ┏ heavy down and right
    j(L, O, O, L),                          // ┐ light down and left
    j(H, O, O, L),                          // ┑ down light and left heavy
    j(L, O, O, H),                          // ┒ down heavy and left light
    j(H, O, O, H),                          // ┓ heavy down and left
    j(O, L, L, O),                          // └ light up and right
    j(O, H, L, O),                          // ┕ up light and right heavy
    j(O, L, H, O),                          // ┖ up heavy and right light
    j(O, H, H, O),                          // ┗ heavy up and right
    j(L, O, L, O),                          // ┘ light up and left
    j(H, O, L, O),                          // ┙ up light and left heavy
    j(L, O, H, O),                          // ┚ up heavy and left light
    j(H, O, H, O),                          // ┛ heavy up and left
    j(O, L, L, L),                          // ├ light vertical and right
    j(O, H, L, L),                          // ┝ vertical light and right heavy
    j(O, L, H, L),                          // ┞ up heavy and right down light
    j(O, L, L, H),                          // ┟ down heavy and right up light
    j(O, L, H, H),                          // ┠ vertical heavy and right light
    j(O, H, H, L),                          // ┡ down light and right up heavy
    j(O, H, L, H),                          // ┢ up light and right down heavy
    j(O, H, H, H),                          // ┣ heavy vertical and right
    j(L, O, L, L),                          // ┤ light vertical and left
    j(H, O, L, L),                          // ┥ vertical light and left heavy
    j(L, O, H, L),                          // ┦ up heavy and left down light
    j(L, O, L, H),                          // ┧ down heavy and left up light
    j(L, O, H, H),                          // ┨ vertical heavy and left light
    j(H, O, H, L),                          // ┩ down light and left up heavy
    j(H, O, L, H),                          // ┪ up light and left down heavy
    j(H, O, H, H),                          // ┫ heavy vertical and left
    j(L, L, O, L),                          // ┬ light down and horizontal
    j(H, L, O, L),                          // ┭ left heavy and right down light
    j(L, H, O, L),                          // ┮ right heavy and left down light
    j(H, H, O, L),                          // ┯ down light and horizontal heavy
    j(L, L, O, H),                          // ┰ down heavy and horizontal light
    j(H, L, O, H),                          // ┱ right light and left down heavy
    j(L, H, O, H),                          // ┲ left light and right down heavy
    j(H, H, O, H),                          // ┳ heavy down and horizontal
    j(L, L, L, O),                          // ┴ light up and horizontal
    j(H, L, L, O),                          // ┵ left heavy and right up light
    j(L, H, L, O),                          // ┶ right heavy and left up light
    j(H, H, L, O),                          // ┷ up light and horizontal heavy
    j(L, L, H, O),                          // ┸ up heavy and horizontal light
    j(H, L, H, O),                          // ┹ right light and left up heavy
    j(L, H, H, O),                          // ┺ left light and right up heavy
    j(H, H, H, O),                          // ┻ heavy up and horizontal
    j(L, L, L, L),                          // ┼ light vertical and horizontal
    j(H, L, L, L),                          // ┽ left heavy and right vertical light
    j(L, H, L, L),                          // ┾ right heavy and left vertical light
    j(H, H, L, L),                          // ┿ vertical light and horizontal heavy
    j(L, L, H, L),                          // ╀ up heavy and down horizontal light
    j(L, L, L, H),                          // ╁ down heavy and up horizontal light
    j(L, L, H, H),                          // ╂ vertical heavy and horizontal light
    j(H, L, H, L),                          // ╃ left up heavy and right down light
    j(L, H, H, L),                          // ╄ right up heavy and left down light
    j(H, L, L, H),                          // ╅ left down heavy and right up light
    j(L, H, L, H),                          // ╆ right down heavy and left up light
    j(H, H, H, L),                          // ╇ down light and up horizontal heavy
    j(H, H, L, H),                          // ╈ up light and down horizontal heavy
    j(H, L, H, H),                          // ╉ right light and left vertical heavy
    j(L, H, H, H),                          // ╊ left light and right vertical heavy
    j(H, H, H, H),                          // ╋ heavy vertical and horizontal
    Line::Dashed(ACROSS, Stroke::Light, 2), // ╌ light double dash horizontal
    Line::Dashed(ACROSS, Stroke::Heavy, 2), // ╍ heavy double dash horizontal
    Line::Dashed(DOWN, Stroke::Light, 2),   // ╎ light double dash vertical
    Line::Dashed(DOWN, Stroke::Heavy, 2),   // ╏ heavy double dash vertical
    j(D, D, O, O),                          // ═ double horizontal
    j(O, O, D, D),                          // ║ double vertical
    j(O, D, O, L),                          // ╒ down single and right double
    j(O, L, O, D),                          // ╓ down double and right single
    j(O, D, O, D),                          // ╔ double down and right
    j(D, O, O, L),                          // ╕ down single and left double
    j(L, O, O, D),                          // ╖ down double and left single
    j(D, O, O, D),                          // ╗ double down and left
    j(O, D, L, O),                          // ╘ up single and right double
    j(O, L, D, O),                          // ╙ up double and right single
    j(O, D, D, O),                          // ╚ double up and right
    j(D, O, L, O),                          // ╛ up single and left double
    j(L, O, D, O),                          // ╜ up double and left single
    j(D, O, D, O),                          // ╝ double up and left
    j(O, D, L, L),                          // ╞ vertical single and right double
    j(O, L, D, D),                          // ╟ vertical double and right single
    j(O, D, D, D),                          // ╠ double vertical and right
    j(D, O, L, L),                          // ╡ vertical single and left double
    j(L, O, D, D),                          // ╢ vertical double and left single
    j(D, O, D, D),                          // ╣ double vertical and left
    j(D, D, O, L),                          // ╤ down single and horizontal double
    j(L, L, O, D),                          // ╥ down double and horizontal single
    j(D, D, O, D),                          // ╦ double down and horizontal
    j(D, D, L, O),                          // ╧ up single and horizontal double
    j(L, L, D, O),                          // ╨ up double and horizontal single
    j(D, D, D, O),                          // ╩ double up and horizontal
    j(D, D, L, L),                          // ╪ vertical single and horizontal double
    j(L, L, D, D),                          // ╫ vertical double and horizontal single
    j(D, D, D, D),                          // ╬ double vertical and horizontal
    Line::Arc([HIGH, HIGH]),                // ╭ light arc down and right
    Line::Arc([LOW, HIGH]),                 // ╮ light arc down and left
    Line::Arc([LOW, LOW]),                  // ╯ light arc up and left
    Line::Arc([HIGH, LOW]),                 // ╰ light arc up and right
    Line::Font,                             // ╱ light diagonal upper right to lower left
    Line::Font,                             // ╲ light diagonal upper left to lower right
    Line::Font,                             // ╳ light diagonal cross
    j(L, O, O, O),                          // ╴ light left
    j(O, O, L, O),                          // ╵ light up
    j(O, L, O, O),                          // ╶ light right
    j(O, O, O, L),                          // ╷ light down
    j(H, O, O, O),                          // ╸ heavy left
    j(O, O, H, O),                          // ╹ heavy up
    j(O, H, O, O),                          // ╺ heavy right
    j(O, O, O, H),                          // ╻ heavy down
    j(L, H, O, O),                          // ╼ light left and heavy right
    j(O, O, L, H),                          // ╽ light up and heavy down
    j(H, L, O, O),                          // ╾ heavy left and light right
    j(O, O, H, L),                          // ╿ heavy up and light down
];

#[cfg(test)]
mod tests {
    use super::LINES;
    use crate::ruled::{End, Line, Stroke, Way};

    // Typed from each character's Unicode name and not from the
    // table: its arms up, right, down and left (`O` none, `L` light,
    // `H` heavy, `D` double), or a dashed line's dashes, weight and
    // way (`-` across, `|` down).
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

    fn stroke(letter: char) -> Option<Stroke> {
        match letter {
            'O' => None,
            'L' => Some(Stroke::Light),
            'H' => Some(Stroke::Heavy),
            'D' => Some(Stroke::Double),
            other => panic!("{other:?} is no stroke"),
        }
    }

    fn line(name: &str) -> Line {
        if name == "font" {
            return Line::Font;
        }
        let (arms, is_an_arc) = name
            .strip_suffix(" arc")
            .map_or((name, false), |arms| (arms, true));
        let letters: Vec<char> = arms.chars().collect();
        match letters[..] {
            [count, weight, way] => Line::Dashed(
                if way == '-' { Way::Across } else { Way::Down },
                stroke(weight).expect("a dashed line's weight"),
                count.to_digit(10).expect("how many dashes"),
            ),
            ['O', 'L', 'L', 'O'] if is_an_arc => Line::Arc([End::High, End::High]),
            ['O', 'O', 'L', 'L'] if is_an_arc => Line::Arc([End::Low, End::High]),
            ['L', 'O', 'O', 'L'] if is_an_arc => Line::Arc([End::Low, End::Low]),
            ['L', 'L', 'O', 'O'] if is_an_arc => Line::Arc([End::High, End::Low]),
            [up, right, down, left] => {
                Line::Join([stroke(left), stroke(right), stroke(up), stroke(down)])
            }
            _ => panic!("{name:?} is no line"),
        }
    }

    #[test]
    fn every_line_of_the_table_is_what_its_character_s_name_says() {
        for ((code, name), drawn) in (0x2500_u32..).zip(NAMES).zip(LINES) {
            let (character, name) = name.split_once(' ').expect("a character and its name");
            let in_order = char::from_u32(code).map(String::from);
            assert_eq!(in_order.as_deref(), Some(character));
            assert_eq!(drawn, line(name), "{character}");
        }
    }
}
