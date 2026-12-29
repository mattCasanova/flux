use flux_blocks::Line;
use flux_math::GridSize;
use flux_terminal::Terminal;

use crate::helpers::{setup, size};
use crate::marks::{nonce, ours};

// A flood many times as long as the scrollback: far more lines than
// may be left above a screen, so most go with no line made of them
// (`waits.rs`). What is kept is the scrollback's length of them, the
// last that left the screen, whole and in order, however the flood
// was fed and whatever the shell had said before it. Under a prompt
// no row is left unmade, and the same is kept.

// Half as many again as the rows a screen keeps above it.
const LINES: usize = 30_000;
const KEPT: [usize; 3] = [1, 1_000, 10_000];
// Longer than any flood here: nothing goes.
const ALL: usize = 1_000_000;
const NARROW: GridSize = size(8, 3);
// Fewer rows are left above a screen so wide.
const WIDE: GridSize = size(700, 3);

#[derive(Clone, Copy, Debug)]
enum Shell {
    // None that sends marks.
    Unmarked,
    // One whose command runs, and writes the flood.
    Running,
    // One at its prompt: the flood is written under it.
    AtPrompt,
}

fn terminal(size: GridSize, shell: Shell, kept: usize) -> Terminal {
    let setup = setup().with_scrollback_lines(kept);
    let (setup, starts) = match shell {
        Shell::Unmarked => (setup, String::new()),
        Shell::Running => (
            setup.with_nonce(nonce()),
            [&ours("A", ""), "> ", &ours("B", ""), "\r\n", &ours("C", "")].concat(),
        ),
        Shell::AtPrompt => (
            setup.with_nonce(nonce()),
            [&ours("A", ""), "> ", &ours("B", ""), "\r\n"].concat(),
        ),
    };
    let mut terminal = Terminal::new(size, setup);
    assert_eq!(terminal.feed(starts.as_bytes()), b"");
    terminal
}

// Numbered lines: most of a row, one in seven of three rows on the
// narrow screen, and one in eleven with nothing but its number's
// colour.
fn flood() -> String {
    (0..LINES)
        .map(|line| match line % 77 {
            0 | 7 | 14 => format!("{line}:{}\r\n", "w".repeat(14)),
            11 | 22 => format!("\x1b[31m{line}\x1b[m\r\n"),
            _ => format!("{line}\r\n"),
        })
        .collect()
}

fn fed(terminal: &mut Terminal, bytes: &[u8], at_once: usize) {
    for piece in bytes.chunks(at_once) {
        assert_eq!(terminal.feed(piece), b"");
    }
}

fn lines(terminal: &mut Terminal) -> Vec<Line> {
    terminal
        .blocks()
        .flat_map(|block| block.lines().cloned().collect::<Vec<_>>())
        .collect()
}

#[test]
fn a_flood_many_times_the_scrollback_leaves_its_last_lines_however_it_is_fed() {
    let flood = flood();
    for size in [NARROW, WIDE] {
        // Every line that leaves the screen, read from a terminal
        // that keeps them all: the last two are on the screen still,
        // over the cursor's row.
        let mut keeps_all = terminal(size, Shell::Unmarked, ALL);
        fed(&mut keeps_all, flood.as_bytes(), flood.len());
        let all = lines(&mut keeps_all);
        let numbers: Vec<usize> = all
            .iter()
            .filter_map(|line| line.text().split(':').next()?.parse().ok())
            .collect();
        let written: Vec<usize> = (0..LINES - 2).collect();
        assert_eq!(numbers, written);
        for shell in [Shell::Unmarked, Shell::Running, Shell::AtPrompt] {
            // A pane with a shell's marks keeps as many lines more as
            // it has rows (`Output::keep_what_the_pane_shows`).
            let more = match shell {
                Shell::Unmarked => 0,
                Shell::Running | Shell::AtPrompt => usize::from(size.rows),
            };
            for kept in KEPT {
                for piece in [flood.len(), 64 * 1_024, 1_000] {
                    let mut terminal = terminal(size, shell, kept);
                    fed(&mut terminal, flood.as_bytes(), piece);
                    let got = lines(&mut terminal);
                    // The rows under a prompt are its own while they
                    // are few, and no line is made of them: its shell
                    // may draw them again (`lift_above_prompt`).
                    let end = match shell {
                        Shell::Unmarked | Shell::Running => all.len(),
                        Shell::AtPrompt => {
                            let last = all.iter().rposition(|line| Some(line) == got.last());
                            last.map_or(0, |last| last + 1)
                        }
                    };
                    assert!(all.len() - end < 1_000, "{shell:?}: {end}");
                    assert!(
                        got == all[end - kept - more..end],
                        "{size:?}, {shell:?}, {kept} kept, fed {piece} bytes at a time"
                    );
                }
            }
        }
    }
}
