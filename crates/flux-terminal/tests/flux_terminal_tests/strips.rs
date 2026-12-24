use std::time::Duration;

use flux_blocks::{BlockId, Command, CommandLine, End, HiddenBytes, Run};
use flux_cells::{Cursor, Row};
use flux_math::{GridSize, PaneHeights, RowPart, RowsTall, RowsUp};
use flux_paneframe::PaneFrame;
use flux_terminal::Terminal;

use crate::generated::{END_OF_LINE, SEEDS, any_size, written};
use crate::helpers::{Dice, setup, size};
use crate::marks::{nonce, ours};

pub(crate) const PANE: GridSize = size(10, 5);
pub(crate) const STRIP: f32 = 1.5;
pub(crate) const HEIGHTS: [f32; 3] = [0.5, 4.0 / 3.0, 2.0];
const A_HAIR: f32 = 0.002;
const SCROLLS: u64 = 0x5c50_11ed;

pub(crate) const fn heights(over: f32, strip: f32) -> PaneHeights {
    PaneHeights {
        over: RowPart::new(over),
        strip: RowsTall::new(strip),
        ..PaneHeights::NONE
    }
}

fn with_strips(size: GridSize, strip: f32) -> Terminal {
    Terminal::in_pane(size, heights(0.0, strip), setup().with_nonce(nonce()))
}

fn after(bytes: &str) -> Terminal {
    let mut terminal = with_strips(PANE, STRIP);
    feed(&mut terminal, bytes);
    terminal
}

pub(crate) fn feed(terminal: &mut Terminal, bytes: &str) {
    assert_eq!(terminal.feed(bytes.as_bytes()), b"");
}

pub(crate) fn frame(terminal: &mut Terminal) -> PaneFrame {
    terminal.latest().frame.expect("something changed")
}

pub(crate) fn prompt() -> String {
    [&ours("A", ""), "> ", &ours("B", "")].concat()
}

pub(crate) fn start() -> String {
    ours("C", "")
}

// A command at a prompt that prints so many numbered rows.
pub(crate) fn ran(rows: u8) -> String {
    let printed: Vec<String> = (1..=rows).map(|number| format!("{number}\r\n")).collect();
    let end = ours("D;0", "");
    [&prompt(), "cmd\r\n", &start(), &printed.concat(), &end].concat()
}

// None is a strip.
pub(crate) type Laid = Vec<(Option<Row>, f32)>;

// What a frame shows, top first, each with how far down it is.
pub(crate) fn laid(frame: &PaneFrame) -> Laid {
    let rows = frame.runs().into_iter().flat_map(|run| {
        let first = run.top.get();
        (0_u8..)
            .zip(run.rows)
            .map(move |(down, row)| (Some(frame.rows()[row].clone()), first + f32::from(down)))
    });
    let strips = frame.strips().iter().map(|strip| (None, strip.top.get()));
    let mut laid: Laid = rows.chain(strips).collect();
    laid.sort_by(|(_, one), (_, next)| one.total_cmp(next));
    laid
}

// The same as text, `-` for a strip, with no empty row at its foot.
pub(crate) fn shown(frame: &PaneFrame) -> Vec<(String, f32)> {
    let text = |row: Option<Row>| {
        row.map_or_else(
            || "-".to_owned(),
            |row| row.cells().iter().map(|cell| cell.character()).collect(),
        )
    };
    let mut shown: Vec<(String, f32)> = laid(frame)
        .into_iter()
        .map(|(row, down)| (text(row), down))
        .collect();
    while shown.pop_if(|(name, _)| name.is_empty()).is_some() {}
    shown
}

pub(crate) fn at<const N: usize>(texts: [(&str, f32); N]) -> Vec<(String, f32)> {
    texts.map(|(text, down)| (text.to_owned(), down)).to_vec()
}

#[test]
fn short_output_starts_at_the_panes_top_with_the_strip_of_its_prompt() {
    let mut terminal = after(&prompt());
    assert_eq!(shown(&frame(&mut terminal)), at([("-", 0.0), (">", 1.5)]));
    feed(&mut terminal, "cmd\r\n");
    feed(&mut terminal, &[&start(), "1"].concat());
    let running = frame(&mut terminal);
    assert_eq!(
        shown(&running),
        at([("-", 0.0), ("> cmd", 1.5), ("1", 2.5)])
    );
    assert_eq!(running.cursor().map(Cursor::row), Some(1));
    assert_eq!(terminal.size(), PANE, "a program has every row of the pane");
}

#[test]
fn a_prompt_at_rest_is_at_the_panes_foot_under_its_strip() {
    let mut terminal = after(&[ran(9), prompt()].concat());
    let rest = frame(&mut terminal);
    assert_eq!(
        shown(&rest),
        at([("7", -0.5), ("8", 0.5), ("9", 1.5), ("-", 2.5), (">", 4.0)])
    );
    assert_eq!(rest.cursor().map(Cursor::row), Some(3));
    terminal.resize(size(4, 3));
    assert_eq!(
        shown(&frame(&mut terminal)),
        at([("9", -0.5), ("-", 0.5), (">", 2.0)]),
        "a new size"
    );
}

#[test]
fn a_running_command_that_fills_the_pane_has_all_of_it() {
    let bytes = [&prompt(), "cmd\r\n", &start(), "1\r\n2\r\n3\r\n4\r\n5"].concat();
    let shown = shown(&frame(&mut after(&bytes)));
    assert_eq!(
        shown,
        at([("1", 0.0), ("2", 1.0), ("3", 2.0), ("4", 3.0), ("5", 4.0)])
    );
}

// Ctrl+C and an empty line leave a prompt; a job's notice is none.
#[test]
fn each_prompt_has_a_strip_whatever_came_of_it_and_no_other_row_has() {
    let mut terminal = with_strips(size(10, 20), STRIP);
    let bytes = [
        "old\r\n",
        &prompt(),
        "^C\r\n",
        &ran(0),
        "note\r\n",
        &prompt(),
    ]
    .concat();
    feed(&mut terminal, &bytes);
    assert_eq!(
        shown(&frame(&mut terminal)),
        at([
            ("old", 0.0),
            ("-", 1.0),
            ("> ^C", 2.5),
            ("-", 3.5),
            ("> cmd", 5.0),
            ("note", 6.0),
            ("-", 7.0),
            (">", 8.5),
        ])
    );
}

#[test]
fn a_prompt_on_a_screen_just_cleared_is_at_the_top_under_its_strip() {
    let alone = at([("-", 0.0), (">", 1.5)]);
    let half = "\x1b[H\x1b[J";
    for clear in ["\x1b[H\x1b[2J", "\x1b[3J\x1b[H\x1b[2J", "\x1bc", half] {
        let mut at_a_prompt = after(&prompt());
        feed(&mut at_a_prompt, &[clear, "> "].concat());
        assert_eq!(shown(&frame(&mut at_a_prompt)), alone, "{clear:?}");
        // Run by a command it is stopped at that command's own top.
        if clear == half {
            continue;
        }
        let run = [
            &prompt(),
            "clear
",
            &start(),
            clear,
            &ours("D;0", ""),
            &prompt(),
        ];
        assert_eq!(shown(&frame(&mut after(&run.concat()))), alone, "{clear:?}");
    }
    let mut erased = after(&[ran(9), prompt()].concat());
    let rest = shown(&frame(&mut erased));
    feed(&mut erased, "\x1b[3J");
    assert_eq!(shown(&frame(&mut erased)), rest, "of the scrollback alone");
}

// zsh's line editor asks for this once it reads a line, and until then.
const EDITS: &str = "\x1b[?2004h";
// What zsh sends before it draws its prompt again.
const AGAIN: &str = "\r\x1b[0m\x1b[27m\x1b[24m\x1b[J";

#[test]
fn a_strip_goes_where_its_prompt_is_drawn_again_with_no_mark() {
    let mut terminal = with_strips(size(10, 20), STRIP);
    let left = [&prompt(), "\r\n"].concat();
    feed(
        &mut terminal,
        &format!("{}{left}{left}{}", ran(1), prompt()),
    );
    let above = [("-", 0.0), ("> cmd", 1.5), ("1", 2.5)];
    let [cmd, line, one] = above;
    feed(
        &mut terminal,
        &[EDITS, "\r\nnote\r\n", AGAIN, "> "].concat(),
    );
    let noted = [
        cmd,
        line,
        one,
        ("-", 3.5),
        (">", 5.0),
        ("-", 6.0),
        (">", 7.5),
        (">", 8.5),
        ("note", 9.5),
        ("-", 10.5),
        (">", 12.0),
    ];
    assert_eq!(shown(&frame(&mut terminal)), at(noted), "a job's notice");
    // By a widget: what the screen had, the prompts left there among it,
    // is erased.
    feed(&mut terminal, &["\x1b[H\x1b[J", AGAIN, "> "].concat());
    let cleared = [cmd, line, one, ("-", 3.5), (">", 5.0)];
    assert_eq!(shown(&frame(&mut terminal)), at(cleared));
    // The rest of a line, a row at a time: the prompt began above.
    for _ in 0..2_u8 {
        feed(
            &mut terminal,
            &["for\x1b[?2004l\r\n", AGAIN, "> ", EDITS].concat(),
        );
    }
    let asked = [
        cmd,
        line,
        one,
        ("-", 3.5),
        ("> for", 5.0),
        ("> for", 6.0),
        (">", 7.0),
    ];
    assert_eq!(shown(&frame(&mut terminal)), at(asked));
}

#[test]
fn a_prompt_keeps_its_strip_when_all_that_is_printed_under_it_has_left_the_screen() {
    let printed = "x\r\n".repeat(2_500);
    let mut terminal = after(&[&prompt(), "\r\n", &printed].concat());
    let _rest = terminal.latest();
    terminal.scroll(RowsUp::new(10_000.0));
    let top = shown(&frame(&mut terminal));
    assert_eq!(top[..3], at([("-", 0.0), (">", 1.5), ("x", 2.5)]));
}

#[test]
fn a_view_in_a_strip_stays_there_while_more_is_written_and_at_a_new_height_of_strips() {
    let mut terminal = after(&[ran(9), prompt()].concat());
    let _rest = terminal.latest();
    terminal.scroll(RowsUp::new(100.0));
    terminal.scroll(RowsUp::new(-1.0));
    let first = |of: &mut Terminal| shown(&frame(of))[..2].to_vec();
    let in_the_strip = at([("-", -1.0), ("> cmd", 0.5)]);
    assert_eq!(first(&mut terminal), in_the_strip);
    feed(&mut terminal, "x\r\ny");
    assert_eq!(first(&mut terminal), in_the_strip);
    terminal.resize_in_pane(PANE, heights(0.0, 2.0));
    assert_eq!(first(&mut terminal), at([("-", -1.0), ("> cmd", 1.0)]));
    terminal.resize_in_pane(PANE, heights(0.0, 2.0));
    assert_eq!(terminal.latest().frame, None, "it is that tall already");
    terminal.scroll(RowsUp::new(-100.0));
    let rest = shown(&frame(&mut terminal));
    assert_eq!(rest.last(), Some(&("y".to_owned(), 4.0)), "at rest again");
}

#[test]
fn the_alternate_screen_and_a_pane_without_marks_have_no_strip() {
    let mut alternate = after(&[&ran(9), &prompt(), "\x1b[?1049h\x1b[Hvi"].concat());
    let front = frame(&mut alternate);
    assert_eq!(shown(&front), at([("vi", 0.0)]));
    let mut plain = Terminal::in_pane(PANE, heights(0.0, 1.0), setup());
    feed(&mut plain, &ran(1));
    assert_eq!(frame(&mut plain).strips(), []);
    plain.resize_in_pane(PANE, heights(0.0, 2.0));
    assert_eq!(plain.latest().frame, None);
}

// As where `ssh` drops while vim or tmux has the screen.
#[test]
fn a_prompt_after_a_program_died_on_the_alternate_screen_has_its_strip_on_the_main_one() {
    let mut terminal = after(&prompt());
    feed(&mut terminal, &["ssh\r\n", &start(), "1\r\n"].concat());
    feed(&mut terminal, "\x1b[?1049h\x1b[2J\x1b[Hvim\r\n~\r\n~");
    assert_eq!(shown(&frame(&mut terminal))[0], ("vim".to_owned(), 0.0));
    feed(&mut terminal, &ours("D;255", "ms=5;"));
    feed(&mut terminal, &prompt());
    let latest = terminal.latest();
    assert_eq!(latest.facts.running, None, "ssh has ended");
    let front = latest.frame.expect("another screen");
    assert_eq!(
        shown(&front),
        at([
            ("-", -1.0),
            ("> ssh", 0.5),
            ("1", 1.5),
            ("-", 2.5),
            (">", 4.0)
        ])
    );
    let ended = front.strips()[0].heads.command.as_ref();
    let end = End::Known {
        exit_code: 255_i32,
        ran_for: Some(Duration::from_millis(5)),
    };
    assert_eq!(ended.map(Command::run), Some(Run::Ended(end)));
    assert_eq!(front.cursor().map(Cursor::column), Some(2));
}

// A pane of any size, and any tenths of a row over.
fn any_pane(dice: &mut Dice) -> (GridSize, f32) {
    let pane = any_size(dice);
    let over = f32::from(u8::try_from(dice.roll(10)).expect("under ten")) / 10.0;
    (pane, over)
}

// Commands of any output, told to two terminals through the same new
// sizes. One has no strips, and is then made tall enough for all of it.
pub(crate) fn any_commands(dice: &mut Dice, strip: f32) -> (Terminal, Vec<Row>, f32) {
    let (mut pane, mut over) = any_pane(dice);
    let strips = [strip, 0.0];
    let mut both = strips.map(|tall| with_strips(pane, tall));
    for (terminal, tall) in both.iter_mut().zip(strips) {
        terminal.resize_in_pane(pane, heights(over, tall));
    }
    for _ in 0..=dice.roll(6) {
        let end_of_line = String::from_utf8_lossy(END_OF_LINE);
        let left = if dice.roll(4) == 0 { "\r\n" } else { "" };
        let again = if left.is_empty() {
            String::new()
        } else {
            prompt()
        };
        let output = written(dice);
        let at_a_prompt = [&prompt(), left, &again].concat();
        let rest = [
            "typed line\r\n",
            &start(),
            &output,
            &end_of_line,
            &ours("D;0", ""),
        ]
        .concat();
        for part in [at_a_prompt, rest] {
            for terminal in &mut both {
                feed(terminal, &part);
            }
            if dice.roll(2) == 0 {
                (pane, over) = any_pane(dice);
                for (terminal, tall) in both.iter_mut().zip(strips) {
                    terminal.resize_in_pane(pane, heights(over, tall));
                }
            }
        }
    }
    let [mut with, mut none] = both;
    for terminal in [&mut with, &mut none] {
        feed(terminal, &prompt());
    }
    none.resize(size(pane.columns, 800));
    let all = frame(&mut none);
    let last = all.cursor().map_or(0, |cursor| usize::from(cursor.row()));
    (
        with,
        all.rows()[..=last].to_vec(),
        f32::from(pane.rows) + over,
    )
}

// All of a pane's rows with a strip above each that begins a prompt, each
// so far down from the first, and how tall they are together.
pub(crate) fn column_of(rows: Vec<Row>, strip: f32) -> (Laid, f32) {
    let mut column = Vec::new();
    let mut foot = 0.0;
    for row in rows {
        if row.cells().first().map(|cell| cell.character()) == Some('>') {
            column.push((None, foot));
            foot += strip;
        }
        column.push((Some(row), foot));
        foot += 1.0;
    }
    (column, foot)
}

// What a pane so tall shows of a column so far down it.
pub(crate) fn seen_from(column: &Laid, from: f32, tall: f32, strip: f32) -> Laid {
    let is_seen = |(row, down): &(Option<Row>, f32)| {
        let its = if row.is_some() { 1.0 } else { strip };
        down + its > A_HAIR && *down < tall - A_HAIR
    };
    column
        .iter()
        .map(|(row, down)| (row.clone(), down - from))
        .filter(is_seen)
        .collect()
}

// Under a column shorter than its pane, the frame's rows are empty.
pub(crate) fn are_alike(mut shown: Laid, column: &Laid, said: &str) {
    let under = shown.split_off(column.len().min(shown.len()));
    assert_eq!(shown.len(), column.len(), "{said}");
    for ((row, down), (theirs, at)) in shown.iter().zip(column) {
        assert_eq!(row, theirs, "{said}");
        assert!((down - at).abs() < A_HAIR, "{said}: {down} and {at}");
    }
    let empty = Some(Row::default());
    assert!(under.iter().all(|(row, _)| *row == empty), "{said}");
}

// The proof that a strip is room and nothing else: a pane's view, in a
// room of any height, from the oldest row to its rest by any fractions,
// shows every row once and
// a strip above each prompt's first, in order, each under the last.
#[test]
fn every_row_and_strip_is_once_in_a_pane_scrolled_through_with_no_gap_and_no_overlap() {
    for seed in 0..SEEDS {
        let mut dice = Dice::new(seed);
        let strip = HEIGHTS[dice.roll(HEIGHTS.len())];
        let (mut terminal, rows, tall) = any_commands(&mut dice, strip);
        let (column, foot) = column_of(rows, strip);
        let rest = (foot - tall).max(0.0);
        let mut scrolls = Dice::new(seed ^ SCROLLS);
        terminal.scroll(RowsUp::new(10_000.0));
        let mut from = 0.0;
        loop {
            let shown = laid(&frame(&mut terminal));
            let said = format!("seed {seed}: strips of {strip}, {from} down in a room of {tall}");
            are_alike(shown, &seen_from(&column, from, tall, strip), &said);
            if from > rest - A_HAIR {
                break;
            }
            let hundredths = u8::try_from(1 + scrolls.roll(250)).expect("under 251");
            let by = f32::from(hundredths) / 100.0;
            terminal.scroll(RowsUp::new(-by));
            from = (from + by).min(rest);
        }
    }
}

// Each strip in view as its block, its folder, its command's line and
// how that went.
fn heads(terminal: &mut Terminal) -> Vec<(BlockId, String, String)> {
    let text = |bytes: &HiddenBytes| String::from_utf8_lossy(bytes.as_bytes()).into_owned();
    frame(terminal)
        .strips()
        .iter()
        .map(|strip| {
            let heads = &strip.heads;
            let folder = heads.prompt.folder.as_ref().map_or_else(String::new, text);
            let command = heads.command.as_ref().map_or_else(String::new, |command| {
                let line = match command.line() {
                    CommandLine::Said(line) => text(line),
                    CommandLine::TooLong | CommandLine::NotKnown => "?".to_owned(),
                };
                format!("{line}: {:?}", command.run())
            });
            (heads.prompt.block, folder, command)
        })
        .collect()
}

#[test]
fn a_strip_says_its_prompts_folder_and_command_and_is_one_block_from_prompt_to_end() {
    let mut terminal = with_strips(size(20, 12), 1.0);
    feed(
        &mut terminal,
        &[&ours("F", "folder=/a;"), &*prompt()].concat(),
    );
    let at_the_prompt = heads(&mut terminal);
    let [(id, folder, command)] = at_the_prompt.as_slice() else {
        panic!("{at_the_prompt:?}");
    };
    assert_eq!((folder.as_str(), command.as_str()), ("/a", ""));
    feed(&mut terminal, &["ls\r\n", &ours("C", "line=ls;")].concat());
    assert_eq!(
        heads(&mut terminal),
        [(*id, "/a".to_owned(), "ls: Running".to_owned())]
    );
    let next = [&ours("D;2", ""), &ours("F", "folder=/b;"), &*prompt()].concat();
    feed(&mut terminal, &next);
    let after = heads(&mut terminal);
    assert_eq!(after.len(), 2, "{after:?}");
    assert_eq!((after[0].0, after[0].1.as_str()), (*id, "/a"));
    assert!(after[0].2.contains("exit_code: 2"), "{after:?}");
    assert_ne!(after[1].0, *id);
    assert_eq!((after[1].1.as_str(), after[1].2.as_str()), ("/b", ""));
    feed(&mut terminal, "\x1b[H\x1b[2J> ");
    let cleared = heads(&mut terminal);
    assert_eq!(cleared.len(), 1, "{cleared:?}");
    assert_eq!((cleared[0].1.as_str(), cleared[0].2.as_str()), ("/b", ""));
}
