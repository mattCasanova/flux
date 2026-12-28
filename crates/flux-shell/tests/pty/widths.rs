// A pane made narrower and wider with a real zsh at its prompt. zsh
// draws the prompt again for each size, from where it takes the prompt
// to be: up as many rows as it was at the width before.

use flux_math::GridSize;

use crate::running::{SIZE, Zsh};

const COMMAND: &str = "print 'o'ne; print 't'wo";
const HALF: &str = "echo half typed";
const LONG: &str = "echo the quick brown fox jumps over the lazy dog and on and on";
const ONE_ROW: &str = "unset HISTFILE\nPS1='user@machine ~/src/flux (main) > '\n";
const TWO_ROWS: &str = "unset HISTFILE\nPS1=$'user@machine ~/src/flux (main) now\\n> '\n";
const WITH_A_RIGHT: &str = "unset HISTFILE\nPS1='user@machine ~/src > '\nRPS1='right'\n";
// What zsh shows in the place of what is above, of a line with more
// rows than the pane.
const MORE_ABOVE: &str = ">....";
const WITH_A_MENU: &str = "unset HISTFILE\nautoload -U compinit; compinit -D\n\
                           PS1='user@machine ~/src/flux (main) > '\nmkdir -p aa_1 aa_2 aa_3\n";
const MENU: [&str; 3] = ["aa_1/", "aa_2/", "aa_3/"];
// To the line's start, and two words on.
const TO_THE_MIDDLE: &str = "\x01\x1bf\x1bf";

// What zsh writes just before it draws a prompt whole.
const DRAWS: &str = "\x1b[0m\x1b[27m\x1b[24m\x1b[J";
const DOWN_AND_UP: [u16; 9] = [70, 47, 30, 21, 12, 25, 33, 64, 80];
const LAST: u16 = 75;

const fn size(columns: u16, rows: u16) -> GridSize {
    GridSize { columns, rows }
}

fn number(count: usize) -> u16 {
    u16::try_from(count).expect("a small number")
}

// All the lines a pane shows, which it shows at every width, each laid
// from a row's start; and the line the cursor is in and how far in.
// What is under that line is not here.
#[derive(Debug)]
struct Lines {
    whole: Vec<String>,
    cursor: (usize, usize),
}

type Shown = (Vec<String>, (u16, u16));

fn laid(line: &str, columns: u16) -> Vec<String> {
    if line.is_empty() {
        return vec![String::new()];
    }
    let characters: Vec<char> = line.chars().collect();
    let rows = characters.chunks(usize::from(columns));
    rows.map(|row| String::from_iter(row).trim_end().to_owned())
        .collect()
}

impl Lines {
    // As a pane has them that is wider than any of them.
    fn of(zsh: &mut Zsh) -> Self {
        let (rows, (column, row)) = zsh.shown_in_the_pane();
        let row = usize::from(row);
        let mut lines = rows;
        lines.truncate(row + 1);
        Self {
            whole: lines,
            cursor: (row, usize::from(column)),
        }
    }

    // The last rows of them, as many as the pane has, and the cursor
    // among those.
    fn at(&self, size: GridSize) -> Shown {
        let (line, cells) = self.cursor;
        let columns = usize::from(size.columns);
        let above: usize = self.whole[..line]
            .iter()
            .map(|line| laid(line, size.columns).len())
            .sum();
        let row = above + cells / columns;
        let lines: Vec<Vec<String>> = self
            .whole
            .iter()
            .map(|whole| laid(whole, size.columns))
            .collect();
        let typed_rows = lines[line].len();
        let mut rows = lines.concat();
        rows.resize(rows.len().max(row + 1), String::new());
        let off = rows.len().saturating_sub(usize::from(size.rows));
        rows.drain(..off);
        if typed_rows > usize::from(size.rows) {
            MORE_ABOVE.clone_into(&mut rows[0]);
        }
        (rows, (number(cells % columns), number(row - off)))
    }
}

// Made narrower and wider a step at a time, and then through every
// width at once, a pane shows what it did. `menu` is what is under the
// prompt, laid out by zsh for each width.
fn holds(zsh: &mut Zsh, rows: u16, menu: &[&str]) {
    let mut lines = Lines::of(zsh);
    for columns in DOWN_AND_UP {
        let before = draws(zsh);
        zsh.resize(size(columns, rows));
        zsh.until("the prompt drawn again", |zsh| draws(zsh) > before);
        until_shown(zsh, &lines, size(columns, rows), menu);
    }
    for columns in DOWN_AND_UP.into_iter().chain([LAST]) {
        zsh.resize(size(columns, rows));
    }
    // Drawn once zsh is done with every size, so nothing comes after.
    zsh.send("Z");
    let (line, cells) = lines.cursor;
    lines.whole[line].insert(cells, 'Z');
    lines.cursor = (line, cells + 1);
    until_shown(zsh, &lines, size(LAST, rows), menu);
}

fn draws(zsh: &Zsh) -> usize {
    String::from_utf8_lossy(&zsh.bytes).matches(DRAWS).count()
}

fn until_shown(zsh: &mut Zsh, lines: &Lines, size: GridSize, menu: &[&str]) {
    let (expected, at) = lines.at(size);
    zsh.until_shown_in_the_pane(&format!("{expected:#?} at {size:?}"), |rows, cursor| {
        let count = expected.len();
        let under: Vec<&str> = rows[count..]
            .iter()
            .flat_map(|row| row.split_whitespace())
            .collect();
        let mut names: Vec<&str> = under;
        names.sort_unstable();
        rows[..count].iter().map(|row| row.trim_end()).eq(&expected)
            && cursor == at
            && names == menu
    });
}

// A command that has run, and a line half typed, in a pane of so many
// rows. What the command printed is held to be whole once more at the
// end, where it has left the pane too.
fn a_prompt_holds(zshrc: &str, typed: &str, moves: &str, rows: u16) {
    let Some(mut zsh) = Zsh::at_a_prompt(zshrc) else {
        return;
    };
    zsh.resize(size(SIZE.columns, rows));
    zsh.run(COMMAND);
    zsh.send(typed);
    zsh.until_shown_in_the_pane(typed, |shown, _| {
        shown.iter().any(|row| row.contains(typed))
    });
    if !moves.is_empty() {
        zsh.send(moves);
        let to = number("echo the ".len());
        zsh.until_shown_in_the_pane("the cursor moved", |_, (column, _)| column == to);
    }
    holds(&mut zsh, rows, &[]);
    let kept: Vec<String> = zsh
        .pane
        .blocks()
        .flat_map(|block| block.lines())
        .map(|line| line.text().to_owned())
        .collect();
    let above = kept.len() - 2;
    assert!(kept[above - 1].ends_with(COMMAND), "{kept:?}");
    assert_eq!(kept[above..], ["one", "two"], "nothing of a prompt after");
}

#[test]
fn a_prompt_of_one_row_is_drawn_once_at_every_width() {
    a_prompt_holds(ONE_ROW, HALF, "", SIZE.rows);
}

#[test]
fn a_prompt_of_two_rows_is_drawn_once_at_every_width() {
    a_prompt_holds(TWO_ROWS, HALF, "", SIZE.rows);
}

#[test]
fn a_prompt_with_one_at_its_right_is_drawn_once_at_every_width() {
    a_prompt_holds(WITH_A_RIGHT, HALF, "", SIZE.rows);
}

#[test]
fn a_typed_line_longer_than_the_pane_is_whole_at_every_width() {
    a_prompt_holds(
        ONE_ROW,
        "echo a line of words that is too long",
        "",
        SIZE.rows,
    );
    a_prompt_holds(TWO_ROWS, LONG, "", SIZE.rows);
}

#[test]
fn a_cursor_in_the_middle_of_a_long_line_is_where_it_was_at_every_width() {
    a_prompt_holds(TWO_ROWS, LONG, TO_THE_MIDDLE, SIZE.rows);
}

// Of ten rows at the narrowest. Of a line that has more than the pane
// zsh shows the last, and says so on the first.
#[test]
fn a_prompt_at_the_foot_of_a_pane_or_taller_than_it_shows_its_last_rows_at_every_width() {
    for rows in [11, 5, 3] {
        a_prompt_holds(TWO_ROWS, LONG, "", rows);
    }
}

#[test]
fn a_menu_under_the_prompt_is_drawn_once_with_it() {
    let Some(mut zsh) = Zsh::at_a_prompt(WITH_A_MENU) else {
        return;
    };
    zsh.run(COMMAND);
    zsh.send("ls aa_\t");
    zsh.until_shown_in_the_pane("a menu", |rows, (column, _)| {
        rows.iter().any(|row| row.contains(MENU[2])) && column > 0
    });
    holds(&mut zsh, SIZE.rows, &MENU);
}

#[test]
fn a_prompt_under_two_left_empty_is_drawn_once_at_every_width() {
    let Some(mut zsh) = Zsh::at_a_prompt(TWO_ROWS) else {
        return;
    };
    zsh.run("print x");
    zsh.run("");
    zsh.run("");
    zsh.send(HALF);
    let expected = (number(HALF.len()), 4);
    zsh.until_shown_in_the_pane(HALF, |rows, cursor| {
        cursor == expected && rows[..5] == ["print x", "x", "", "", HALF]
    });
    holds(&mut zsh, SIZE.rows, &[]);
}

// The pane's own clear sends zsh nothing: it finds its prompt at the
// pane's top by counting rows up from its cursor, as ever.
#[test]
fn a_prompt_after_the_pane_s_own_clear_is_alone_and_drawn_once_at_every_width() {
    let Some(mut zsh) = Zsh::at_a_prompt(TWO_ROWS) else {
        return;
    };
    zsh.run("print x");
    zsh.run("");
    zsh.send(HALF);
    let typed = number(HALF.len());
    zsh.until_shown_in_the_pane(HALF, |rows, (column, _)| {
        column == typed && rows.iter().any(|row| row == HALF)
    });
    assert_eq!(zsh.pane.clear(), Ok(()));
    zsh.until_shown_in_the_pane("the prompt alone", |rows, cursor| {
        cursor == (typed, 0) && rows[0] == HALF && rows[1..].iter().all(String::is_empty)
    });
    holds(&mut zsh, SIZE.rows, &[]);
    zsh.send("\x15print y\r");
    zsh.until_shown_in_the_pane("a command run after", |rows, _| {
        rows.iter().any(|row| row == "y") && !rows.iter().any(|row| row == "x")
    });
}

// Each leaves lines on the screen above the prompt that is open, or in
// it, that no mark told of.
#[test]
fn a_prompt_under_other_lines_is_drawn_once_and_they_are_whole() {
    let notice = "[1]  + done       sleep 0.2";
    for (command, typed, until) in [
        ("sleep 0.2 &", HALF, notice),
        (
            "print x",
            "for i in a b; do\recho half typed",
            "for> echo half typed",
        ),
        (
            "print x",
            "echo one\x1b\recho two\x1b\recho half typed",
            HALF,
        ),
        ("print x", "echo half typed\x0c", HALF),
    ] {
        let Some(mut zsh) = Zsh::at_a_prompt(TWO_ROWS) else {
            return;
        };
        zsh.run(command);
        zsh.send(typed);
        zsh.until_shown_in_the_pane(until, |rows, (column, row)| {
            let line = &rows[usize::from(row)];
            rows.iter().any(|one| one.contains(until))
                && line.contains(HALF)
                && line.trim_end().len() == usize::from(column)
        });
        holds(&mut zsh, SIZE.rows, &[]);
    }
}

// zsh is told nothing of what a job prints. At the first draw after, it
// goes up a row from under it and erases that; the rest stays.
#[test]
fn what_a_job_prints_at_a_prompt_of_two_rows_is_not_erased_at_any_width_after() {
    let Some(mut zsh) = Zsh::at_a_prompt(TWO_ROWS) else {
        return;
    };
    zsh.run("{ sleep 0.2; print 'log one'; print 'log two' } &!");
    zsh.send(HALF);
    zsh.until_shown_in_the_pane("what the job prints", |rows, (column, _)| {
        rows.iter().any(|row| row == "log two") && column == 0
    });
    zsh.resize(size(79, SIZE.rows));
    zsh.until_shown_in_the_pane("the prompt under it", |rows, (column, row)| {
        let row = usize::from(row);
        column == number(HALF.len())
            && rows[row - 2] == format!("{HALF}log one")
            && rows[row] == HALF
    });
    holds(&mut zsh, SIZE.rows, &[]);
}

// By a widget of the person's own, with two empty prompts above.
#[test]
fn a_prompt_after_a_clear_by_an_erase_from_home_is_drawn_once_at_every_width() {
    let clears = "clears() { print -n '\\e[H\\e[J'; zle reset-prompt }\nzle -N clears\nbindkey '^T' clears\n";
    let Some(mut zsh) = Zsh::at_a_prompt(&[TWO_ROWS, clears].concat()) else {
        return;
    };
    zsh.run("print x");
    zsh.run("");
    zsh.run("");
    zsh.send(format!("{HALF}\x14"));
    let expected = (number(HALF.len()), 2);
    zsh.until_shown_in_the_pane("nothing above but the command", |rows, cursor| {
        cursor == expected && rows[..3] == ["print x", "x", HALF]
    });
    holds(&mut zsh, SIZE.rows, &[]);
}
