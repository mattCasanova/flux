use flux_cells::Row;
use flux_math::{GridSize, RowsUp};
use flux_paneframe::{Facts, Latest};
use flux_terminal::Terminal;

use crate::helpers::{rows, setup, shown, size};
use crate::marks::{nonce, ours};

const SIZE: GridSize = GridSize {
    columns: 10,
    rows: 4,
};

// The same bytes in a pane that reads the marks in them and in one
// that has no nonce to read them by.
struct Two {
    marked: Terminal,
    plain: Terminal,
}

impl Two {
    fn keeping(lines: usize) -> Self {
        let setup = setup().with_scrollback_lines(lines);
        Self {
            marked: Terminal::new(SIZE, setup.clone().with_nonce(nonce())),
            plain: Terminal::new(SIZE, setup),
        }
    }

    fn fed(bytes: &str) -> Self {
        let mut two = Self::keeping(100);
        two.feed(bytes);
        two
    }

    fn feed(&mut self, bytes: &str) {
        for terminal in [&mut self.marked, &mut self.plain] {
            let _answers = terminal.feed(bytes.as_bytes());
        }
    }

    fn latest(&mut self) -> [Latest; 2] {
        // But for what only marks tell.
        let marked = Latest {
            facts: Facts::NONE,
            started: Vec::new(),
            names: None,
            ..self.marked.latest()
        };
        [marked, self.plain.latest()]
    }

    fn show(&mut self, said: &str) {
        let [marked, plain] = self.latest();
        assert!(marked.frame.is_some(), "{said}");
        assert_eq!(marked, plain, "{said}");
    }
}

fn start() -> String {
    ours("C", "")
}

fn end() -> String {
    ours("D;0", "")
}

// A prompt, `cmd`, five lines and the next prompt.
fn ran() -> String {
    [
        "> cmd\r\n",
        &start(),
        "1\r\n2\r\n3\r\n4\r\n5\r\n",
        &end(),
        "> ",
    ]
    .concat()
}

#[test]
fn a_pane_shows_the_same_after_a_command_and_when_its_size_changes() {
    let mut two = Two::fed(&ran());
    two.show("the prompt under the last of the output");
    for (columns, tall) in [(10, 9), (3, 9), (3, 2), (12, 5)] {
        for terminal in [&mut two.marked, &mut two.plain] {
            terminal.resize(size(columns, tall));
        }
        two.show("a new size");
    }
}

// Ctrl+L, `clear` as macOS and as Linux write it, and a program that
// erases the scrollback alone.
#[test]
fn a_pane_shows_the_same_after_each_clear() {
    for clear in [
        "\x1b[H\x1b[2J",
        "\x1b[3J\x1b[H\x1b[2J",
        "\x1b[H\x1b[2J\x1b[3J",
        "\x1b[3J",
        "\x1bc",
    ] {
        let mut at_the_prompt = Two::fed(&ran());
        at_the_prompt.feed(clear);
        at_the_prompt.feed("> ");
        at_the_prompt.show(clear);
        let mut run = Two::fed(&ran());
        run.feed(&["clear\r\n", &start(), clear].concat());
        run.show(clear);
        run.feed(&[&end(), "> "].concat());
        run.show(clear);
    }
}

// The rows a mark takes are off the screen, and the pane shows them.
#[test]
fn a_pane_asked_to_keep_no_lines_still_shows_what_a_command_printed() {
    for lines in [0, 1, 3] {
        let mut two = Two::keeping(lines);
        two.feed(&ran());
        two.show("a command");
        two.feed(&["cmd\r\n", &start(), "6\r\n", &end(), "> "].concat());
        two.show("and another");
    }
}

// The cases in which a pane with marks shows another thing than one
// without, each as the marked one has it and as the plain one has it.
type Shown = (Vec<Row>, (u16, u16));

fn both(bytes: &str) -> [Shown; 2] {
    let Two {
        mut marked,
        mut plain,
    } = Two::fed(bytes);
    [shown(&mut marked), shown(&mut plain)]
}

// zsh ends the line itself first, so its prompt never comes to this.
#[test]
fn a_command_that_leaves_the_cursor_in_its_output_has_the_next_prompt_under_all_of_it() {
    assert_eq!(
        both(&[&start(), "a\r\nb", &end(), "> "].concat()),
        [
            (rows(["a", "b", ">", ""]), (2, 2)),
            (rows(["a", "b>", "", ""]), (3, 1)),
        ],
        "part way along a row"
    );
    assert_eq!(
        both(&[&start(), "a\r\nb\r\nc\x1b[A\r", &end(), "> "].concat()),
        [
            (rows(["a", "b", "c", ">"]), (2, 3)),
            (rows(["a", ">", "c", ""]), (2, 1)),
        ],
        "over rows it wrote"
    );
}

// The screen's first row is the command's own first.
#[test]
fn a_program_cannot_go_above_its_own_output_to_write_over_what_was_there() {
    for go in ["\x1b[H", "\x1b[9A\r"] {
        assert_eq!(
            both(&["> cmd\r\n", &start(), "a\r\n", go, "X"].concat()),
            [
                (rows(["> cmd", "X", "", ""]), (1, 1)),
                (rows(["X cmd", "a", "", ""]), (1, 0)),
            ],
            "{go:?}"
        );
    }
}

// What zsh writes after output that ended no line: its `%`, blanks as
// far as the next row, and back to that row's start.
#[test]
fn a_prompt_after_output_that_ended_no_line_begins_a_line_and_is_not_joined_to_it() {
    let bytes = [&start(), "ab%         \r \r", &end(), "> "].concat();
    let mut two = Two::fed(&bytes);
    for terminal in [&mut two.marked, &mut two.plain] {
        let (rows, cursor) = shown(terminal);
        assert_eq!(rows[0].cells()[..3], *Row::from("ab%").cells());
        assert!(rows[0].cells()[3..].iter().all(|cell| cell.is_blank()));
        assert_eq!((&rows[1], cursor), (&Row::from(">"), (2, 1)));
        terminal.resize(size(14, 4));
    }
    let wider = |terminal: &mut Terminal| shown(terminal).0[..2].to_vec();
    assert_eq!(wider(&mut two.marked), rows(["ab%", ">"]));
    assert_eq!(wider(&mut two.plain), rows(["ab%       >", ""]));
}

// The library's erase of a screen with nothing on it leaves a blank
// row above it, and a command's start has just emptied the screen.
#[test]
fn a_scroll_up_after_clear_has_run_finds_one_blank_row_more() {
    let clear = ["> clear\r\n", &start(), "\x1b[3J\x1b[H\x1b[2J"].concat();
    let mut two = Two::fed(&clear);
    two.show("at rest");
    let up = [&mut two.marked, &mut two.plain].map(|terminal| {
        terminal.scroll(RowsUp::new(9.0));
        shown(terminal)
    });
    let blank_under = rows(["> clear", "", "", ""]);
    assert_eq!(up, [(blank_under.clone(), (0, 2)), (blank_under, (0, 1))]);
}

fn both_at(mut two: Two, new: GridSize, then: &str) -> [Shown; 2] {
    for terminal in [&mut two.marked, &mut two.plain] {
        terminal.resize(new);
        let _answers = terminal.feed(then.as_bytes());
    }
    [shown(&mut two.marked), shown(&mut two.plain)]
}

// What a plain screen has let go of or cut, a pane with marks may
// still have, as the rows over its prompt are lines kept.
#[test]
fn a_pane_with_marks_has_a_little_more_to_show_at_some_new_sizes() {
    let list_under_the_prompt = [&start(), "a\r\n", &end(), "> \r\nx\r\ny\x1b[2A\x1b[2G"].concat();
    assert_eq!(
        both_at(Two::fed(&list_under_the_prompt), size(10, 3), ""),
        [
            (rows([">", "x", "y"]), (1, 0)),
            (rows(["a", ">", "x"]), (1, 1)),
        ],
        "a shorter pane, with rows under the cursor"
    );

    let mut keeps_none = Two::keeping(0);
    keeps_none.feed(&ran());
    assert_eq!(
        both_at(keeps_none, size(10, 6), ""),
        [
            (rows(["2", "3", "4", "5", ">", ""]), (2, 4)),
            (rows(["3", "4", "5", ">", "", ""]), (2, 3)),
        ],
        "a taller pane that keeps no lines"
    );

    assert_eq!(
        both_at(Two::fed(&ran()), size(10, 6), "\x1b[3J"),
        [
            (rows(["1", "2", "3", "4", "5", ">"]), (2, 5)),
            (rows(["3", "4", "5", ">", "", ""]), (2, 3)),
        ],
        "a taller pane whose scrollback is erased"
    );
}

// As a shell draws its prompt again for a new size, from where it took
// it to be at the last: here two rows too far up.
#[test]
fn only_an_open_prompt_is_drawn_where_it_was() {
    let again = "\r\x1b[A\x1b[A\x1b[0m\x1b[27m\x1b[24m\x1b[J> ls";
    let above = [&start(), "a\r\nb\r\n", &end()].concat();
    let at_a_prompt = [&above, &ours("A", ""), "> ", &ours("B", ""), "ls"].concat();
    let still_drawn = [&above, "note\r\n", &ours("A", ""), "> ls"].concat();
    let its_start_missed = [&above, "note\r\n", &ours("B", ""), "ls"].concat();
    let runs = [&at_a_prompt, "\r\n", &start(), "x\r\ny\r\nz"].concat();
    for (bytes, marked, plain) in [
        (&at_a_prompt, ["a", "b", "> ls", ""], ["> ls", "", "", ""]),
        (
            &still_drawn,
            ["a", "b", "note", "> ls"],
            ["a", "> ls", "", ""],
        ),
        (
            &its_start_missed,
            ["a", "b", "note", "> ls"],
            ["a", "> ls", "", ""],
        ),
        // The command's own rows, which it may erase.
        (
            &runs,
            ["a", "b", "> ls", "> ls"],
            ["a", "b", "> ls", "> ls"],
        ),
    ] {
        let mut two = Two::fed(bytes);
        two.feed(again);
        let shown = [&mut two.marked, &mut two.plain].map(|terminal| shown(terminal).0);
        assert_eq!(shown, [rows(marked), rows(plain)]);
    }
}
