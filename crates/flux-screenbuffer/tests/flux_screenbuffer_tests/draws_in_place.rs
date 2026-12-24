use flux_screenbuffer::ScreenBuffer;

use crate::helpers::screen;
use crate::lifting::{Cut, at, column, cut_at_mark, ended, feed, given};

// Programs that draw in place, by moves from where the cursor is,
// as a shell's own editor and an inline menu do: each a run of what
// it writes at a time.
const BAR: [&str; 5] = [
    "get\r\n[    ]  0%",
    "\r\x1b[K[\x1b[42m  \x1b[m  ] 50%",
    "\r\x1b[K[\x1b[42m    \x1b[m]100%",
    "\r\n",
    "done\r\n",
];
const MENU: [&str; 5] = [
    "\x1b[?25lpick\r\n> one\r\n  two\r\n  three",
    "\x1b[2A\r\x1b[J  one\r\n\x1b[7m> two\x1b[m\r\n  three",
    "\x1b[2A\r\x1b[J  one\r\n  two\r\n\x1b[7m> three\x1b[m",
    "\x1b[3A\r\x1b[J\x1b[?25h",
    "three\r\n",
];
// Two rows of prompt, a line typed past the edge, a list of choices
// under it and gone again, and the whole prompt drawn once more.
const PROMPT: [&str; 6] = [
    "~/src main\r\n$ ",
    "echo a b c d e f g",
    "\r\n\x1b[Jcat  cd\r\ncp   cut\x1b[2A\r\x1b[5C",
    "\x1b[J h",
    "\x1b[2A\r\x1b[J~/src main\r\n$ echo done",
    "\r\ndone\r\n",
];

// With the rows above taken at the program's start, all it shows
// from its own first row down is, after each thing it writes, what
// it shows on a screen where nothing was taken, and so is where its
// cursor is. On a roomy screen, and at the foot of a small one.
#[test]
fn a_program_that_draws_in_place_shows_the_same_with_the_rows_above_it_taken() {
    let before = "one\r\ntwo\r\nthree\r\nfour\r\n";
    for (name, program) in [("bar", &BAR[..]), ("menu", &MENU), ("prompt", &PROMPT)] {
        for rows in [5, 6, 24] {
            for cut in Cut::BOTH {
                let mut whole = screen(16, rows);
                feed(&mut whole, before);
                let mut lifted = screen(16, rows);
                let taken = given(cut_at_mark(&mut lifted, before, cut, ""));
                assert_eq!(taken, ended(&["one", "two", "three", "four"]));
                for (step, bytes) in program.iter().enumerate() {
                    feed(&mut whole, bytes);
                    feed(&mut lifted, bytes);
                    let said = format!("{name}, step {step}, {rows} rows, {cut:?}");
                    let theirs = column(&whole);
                    let ours = column(&lifted);
                    assert_eq!(theirs.get(4..).unwrap_or_default(), ours, "{said}");
                    let down = |screen: &ScreenBuffer| {
                        screen.above(usize::MAX).len() + usize::from(screen.cursor().row())
                    };
                    assert_eq!(down(&whole), down(&lifted) + 4, "{said}");
                    assert_eq!(at(&whole).0, at(&lifted).0, "{said}");
                }
            }
        }
    }
}
