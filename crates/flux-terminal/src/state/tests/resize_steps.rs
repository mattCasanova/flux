//! A change of both rows and width is made in two steps, rows first,
//! so the blocks can be read between ([`TerminalState::resize`]).
//! Two calls must leave alacritty's terminal as one does: the grid
//! with its history, cell by cell, the cursor and the saved cursor,
//! the modes, the scroll region, the tab stops and the other screen.
//! Not alacritty's cursor for its vi mode, which two calls can clamp
//! to another line while the view is scrolled back: it is read only
//! in vi mode, which Flux never enters, and set afresh on entering.

use super::*;

/// The same numbers on every run (a linear congruential generator).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % u64::try_from(n).unwrap()).unwrap()
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

/// A line of text, wide characters and blanks in it, about `len`
/// cells long.
fn text(dice: &mut Dice, n: usize, len: usize) -> String {
    let mut line = format!("L{n}:");
    while line.chars().count() < len {
        line.push(match dice.below(8) {
            0 => '漢',
            1 => ' ',
            _ => 'x',
        });
    }
    line
}

/// A request now and then among the lines: a scroll region, a tab
/// stop set or all cleared, the cursor saved, origin or insert mode,
/// autowrap off or on.
fn request(dice: &mut Dice, cols: usize, rows: usize) -> String {
    match dice.below(8) {
        0 => {
            let top = dice.below(rows) + 1;
            format!("\x1b[{top};{}r", top + dice.below(rows - top + 1))
        }
        1 => format!("\x1b[{}G\x1bH", dice.below(cols) + 1),
        2 => "\x1b[3g".to_string(),
        3 => "\x1b7".to_string(),
        4 => "\x1b[?6h".to_string(),
        5 => "\x1b[4h".to_string(),
        6 => "\x1b[?7l".to_string(),
        _ => "\x1b[?7h".to_string(),
    }
}

/// A terminal grown from `seed`: lines about the width, requests
/// among them, the cursor moved now and then, a full-screen program
/// up one time in five, the view scrolled back one in five; and the
/// size to change it to, both rows and width other than its own.
fn grown(seed: u64) -> (TerminalState, (usize, usize)) {
    let mut dice = Dice(seed);
    let (cols, rows) = (
        dice.pick(&[4, 8, 14, 20, 31, 45]),
        dice.pick(&[2, 3, 5, 8, 12]),
    );
    let mut state = TerminalState::new(
        cols,
        rows,
        dice.pick(&[0, 2, 5, 50]),
        ResolvedTheme::default(),
    );
    for n in 0..=dice.below(40) {
        let len = dice.pick(&[0, 3, cols - 1, cols, cols + 1, 2 * cols, 3 * cols + 2]);
        let mut bytes = text(&mut dice, n, len);
        if dice.below(4) > 0 {
            bytes += "\r\n";
        }
        if dice.below(8) == 0 {
            bytes += &request(&mut dice, cols, rows);
        }
        state.feed(bytes.as_bytes());
    }
    if dice.below(2) == 0 {
        state.feed(format!("\x1b[{};{}H", dice.below(rows) + 1, dice.below(cols) + 1).as_bytes());
    }
    if dice.below(5) == 0 {
        state.feed(format!("\x1b[?1049h{}", text(&mut dice, 0, cols + 3)).as_bytes());
    }
    if dice.below(5) == 0 {
        let back = i32::try_from(dice.below(20) + 1).unwrap();
        state.term.scroll_display(Scroll::Delta(back));
    }
    let to_cols = *[4, 8, 14, 20, 31, 45, 80]
        .iter()
        .filter(|&&c| c != cols)
        .nth(dice.below(6))
        .unwrap();
    let to_rows = *[2, 3, 5, 8, 12, 24]
        .iter()
        .filter(|&&r| r != rows)
        .nth(dice.below(5))
        .unwrap();
    (state, (to_cols, to_rows))
}

/// What differs between two terminals, if anything: the size, a row
/// of the grid or the history, or the rest of what a call leaves.
fn difference(a: &TerminalState, b: &TerminalState) -> Option<String> {
    let (ga, gb) = (a.term.grid(), b.term.grid());
    let size = |g: &alacritty_terminal::Grid<_>| {
        (
            g.columns(),
            g.screen_lines(),
            g.history_size(),
            g.display_offset(),
        )
    };
    if size(ga) != size(gb) {
        return Some(format!("size {:?} and {:?}", size(ga), size(gb)));
    }
    let top = -i32::try_from(ga.history_size()).unwrap();
    if let Some(line) =
        (top..i32::try_from(ga.screen_lines()).unwrap()).find(|&l| ga[Line(l)] != gb[Line(l)])
    {
        return Some(format!(
            "line {line}: {:?} and {:?}",
            a.row_text(line),
            b.row_text(line)
        ));
    }
    let rest = |s: &TerminalState| {
        format!(
            "{:?} {:?} {:?} {:?}",
            s.term.mode(),
            s.term.grid().cursor,
            s.term.grid().saved_cursor,
            s.term.selection
        )
    };
    (rest(a) != rest(b)).then(|| format!("{} and {}", rest(a), rest(b)))
}

/// Bytes that show what the grid does not: the scroll region (three
/// index downs at the foot), the tab stops (tabs over a row), the
/// saved cursor (DECRC) and the other screen (a switch).
fn probes(state: &TerminalState) -> [String; 4] {
    let switch = if state.is_alt_screen() {
        "\x1b[?1049l"
    } else {
        "\x1b[?1049h"
    };
    [
        format!("\x1b[{};1H\x1bD\x1bD\x1bDP", state.rows),
        format!("\r{}", "\tT".repeat(state.cols / 4 + 2)),
        "\x1b8S".to_string(),
        switch.to_string(),
    ]
}

/// Flux's change of rows and width, against one call to alacritty and
/// the history settled after, on 400 grown terminals: the same after
/// the change and after each probe. Wrong build: the history settled
/// between the two steps (lines thrown away that one call keeps).
#[test]
fn a_change_made_in_two_steps_leaves_what_one_call_leaves() {
    for seed in 0..400 {
        let (mut flux, (cols, rows)) = grown(seed);
        let (mut one, _) = grown(seed);
        assert!(flux.resize(cols, rows));
        one.term.resize(TermDimensions { cols, rows });
        (one.cols, one.rows) = (cols, rows);
        one.settle_history();
        assert_eq!(
            difference(&flux, &one),
            None,
            "seed {seed}, to {cols} by {rows}"
        );
        for probe in probes(&one) {
            flux.feed(probe.as_bytes());
            one.feed(probe.as_bytes());
            assert_eq!(
                difference(&flux, &one),
                None,
                "seed {seed}, after {probe:?}"
            );
        }
    }
}
