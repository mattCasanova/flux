use flux_math::{PaneHeights, RowsTall, RowsUp};
use flux_paneframe::{BoxStands, PaneFrame};
use flux_terminal::{Prompt, Terminal};

use crate::generated::SEEDS;
use crate::helpers::{Dice, setup, size};
use crate::marks::{nonce, ours};
use crate::strips::{
    HEIGHTS, PANE, STRIP, any_commands, are_alike, at, column_of, feed, frame, heights, laid,
    seen_from, shown, start,
};

// Its header's room among it, in a pane of five rows: two and a half are
// above it.
const TALL: f32 = 2.5;
const ALTERNATE: &str = "\x1b[?1049h\x1b[H";
const MAIN: &str = "\x1b[?1049l";

pub(crate) const fn with_a_box(over: f32, strip: f32, input_box: f32) -> PaneHeights {
    PaneHeights {
        input_box: RowsTall::new(input_box),
        ..heights(over, strip)
    }
}

fn pane() -> Terminal {
    let setup = setup().with_nonce(nonce());
    Terminal::in_pane(PANE, with_a_box(0.0, STRIP, TALL), setup)
}

// As zsh's is in Flux: nothing is drawn.
pub(crate) fn opens() -> String {
    [&*ours("A", ""), &ours("B", "")].concat()
}

pub(crate) fn ends() -> String {
    ours("D;0", "")
}

pub(crate) fn stands(frame: &PaneFrame) -> Option<BoxStands> {
    frame.input_box().map(|room| room.stands)
}

pub(crate) fn after(terminal: &mut Terminal, bytes: &str) -> PaneFrame {
    feed(terminal, bytes);
    take(terminal)
}

// Who has the keys, and what is drawn, are one answer.
pub(crate) fn take(terminal: &mut Terminal) -> PaneFrame {
    let latest = terminal.latest();
    let frame = latest.frame.expect("something changed");
    assert_eq!(latest.facts.box_is_open, stands(&frame) == OPEN);
    frame
}

const OPEN: Option<BoxStands> = Some(BoxStands::Open);
const DIM: Option<BoxStands> = Some(BoxStands::Dim);

#[test]
fn a_box_is_there_from_the_first_frame_open_until_a_line_is_taken_and_dim_until_the_next() {
    let mut terminal = pane();
    let first = take(&mut terminal);
    assert_eq!(stands(&first), OPEN);
    assert!(first.input_box().is_some_and(|room| room.heads.is_none()));
    assert!(first.cursor().is_some(), "the shell's, until a prompt");
    let folder = ours("F", "folder=/a;");
    for (written, stood, rows) in [
        ("hello\r\n", OPEN, at([("hello", 0.5)])),
        (&*folder, OPEN, at([("hello", 0.5)])),
        (&*ours("A", ""), OPEN, at([("hello", 1.5)])),
        (&*ours("B", ""), OPEN, at([("hello", 1.5)])),
        (&*ours("R", "to=1;last=1;taken;"), DIM, at([("-", 0.0)])),
        // The box takes no row of the shell's own.
        ("ls\r\n", DIM, at([("-", -1.0), ("ls", 0.5)])),
        (&*start(), DIM, at([("-", -1.0), ("ls", 0.5)])),
        ("out", DIM, at([("-", -1.0), ("ls", 0.5), ("out", 1.5)])),
        // With the row its cursor is left on, as no prompt is there yet.
        (&*ends(), DIM, at([("ls", -0.5), ("out", 0.5)])),
        (
            &*ours("A", ""),
            DIM,
            at([("-", -1.0), ("ls", 0.5), ("out", 1.5)]),
        ),
        (
            &*ours("B", ""),
            OPEN,
            at([("-", -1.0), ("ls", 0.5), ("out", 1.5)]),
        ),
    ] {
        let now = after(&mut terminal, written);
        assert_eq!(stands(&now), stood, "{written:?}");
        assert_eq!(shown(&now), rows, "{written:?}");
        assert_eq!(terminal.size(), PANE, "the program has every row");
    }
}

#[test]
fn the_box_has_the_keys_from_a_prompts_end_until_a_line_is_taken_there_on_the_main_screen() {
    let mut terminal = pane();
    let (drawing, drawn) = (ours("A", ""), ours("B", ""));
    let (goes_on, taken) = (ours("S", ""), ours("R", "to=1;last=1;taken;"));
    let refused = ours("R", "to=1;last=;cut;");
    for (written, open) in [
        ("", true),
        (&*drawing, true),
        ("> ", true),
        (&drawn, true),
        ("typed", true),
        // A job's in the background.
        (ALTERNATE, false),
        (MAIN, true),
        ("\x1b[H\x1b[2J", true),
        (&drawing, false),
        (&drawn, true),
        (&start(), false),
        ("out\r\n", false),
        (&ends(), false),
        // The rest of an unfinished line is read elsewhere.
        (&opens(), true),
        (&goes_on, false),
        ("more", false),
        (&goes_on, false),
        // An interrupt there.
        (&opens(), true),
        (&refused, true),
        (&taken, false),
        ("line", false),
        // It ran nothing.
        (&opens(), true),
        (&ours("S;x", ""), false),
        (&start(), false),
        // What a command reads is no line of the shell's.
        (&goes_on, false),
        (&ends(), false),
        // Its start was missed.
        (&drawn, true),
        // A command's was, and its end closes it all the same.
        (&ends(), false),
    ] {
        feed(&mut terminal, written);
        let facts = terminal.latest().facts;
        assert_eq!(facts.box_is_open, open, "{written:?}");
        assert_eq!(terminal.latest().facts, facts, "with no frame too");
    }
}

#[test]
fn an_open_box_heads_the_prompt_in_the_place_of_its_strip_and_has_the_caret() {
    let mut terminal = pane();
    let open = after(
        &mut terminal,
        &[&ours("F", "folder=/a;"), &*opens()].concat(),
    );
    assert_eq!((open.strips(), open.cursor()), (&[][..], None));
    let room = open.input_box().expect("it is open");
    assert_eq!(room.tall, RowsTall::new(TALL));
    let heads = room.heads.as_ref().expect("a prompt");
    assert_eq!(heads.command, None);
    let prompt = terminal.latest().facts.prompt;
    assert_eq!(prompt.as_ref(), Some(&heads.prompt));
    assert!(prompt.is_some_and(|prompt| prompt.folder.is_some()));
    assert_eq!(open.runs(), [], "all above it is blank");

    let runs = after(&mut terminal, &["ls\r\n", &start(), "out"].concat());
    assert_eq!(stands(&runs), DIM);
    assert!(runs.cursor().is_some(), "it is the program's again");
    assert_eq!(runs.strips().len(), 1, "and the prompt has a strip");
}

// Nothing the shell writes at its prompt is hidden: a job's words, a message
// of its line editor's, what was typed before there was a box, a prompt that
// is not blank.
#[test]
fn what_is_on_an_open_prompts_rows_is_in_view_above_the_box() {
    let mut terminal = pane();
    let _open = after(&mut terminal, &opens());
    let typed = after(&mut terminal, "typed");
    assert_eq!(shown(&typed), at([("typed", 1.5)]));
    assert_eq!(typed.cursor(), None, "the caret is the box's");
    assert_eq!(shown(&after(&mut terminal, "\r\x1b[K")), []);
    let told = after(&mut terminal, "\r\n[1] done\r\n");
    assert_eq!(shown(&told), at([("", 0.5), ("[1] done", 1.5)]));
    assert_eq!((stands(&told), told.strips()), (OPEN, &[][..]));
}

// One row fewer than would need the room below.
#[test]
fn a_command_whose_rows_fit_above_the_box_never_makes_it_go() {
    let bytes = [&*opens(), "ls\r\n", &start(), "1\r\n2", "\r\x1b[K3\r\n"].concat();
    let bytes = [bytes.trim_end(), &ends(), &opens()].concat();
    let mut terminal = pane();
    let mut has_stood = false;
    for byte in bytes.as_bytes() {
        let _none = terminal.feed(&[*byte]);
        let stands = stands(&take(&mut terminal));
        assert!(stands.is_some() || !has_stood, "{terminal:?}");
        has_stood = stands.is_some();
    }
    assert!(has_stood);
}

#[test]
fn a_command_that_comes_to_more_rows_than_are_above_the_box_has_the_pane_until_the_next_prompt() {
    for (input_box, fit) in [(2.5, 2_u8), (2.0, 3), (1.9, 3), (1.0, 4), (4.0, 1)] {
        let mut terminal = pane();
        terminal.resize_in_pane(PANE, with_a_box(0.0, STRIP, input_box));
        feed(
            &mut terminal,
            &[&*opens(), "ls\r\n", &start(), "1"].concat(),
        );
        for row in 2..=fit {
            let shown = after(&mut terminal, &format!("\r\n{row}"));
            assert_eq!(stands(&shown), DIM, "{row} rows by one of {input_box}");
        }
        let gone = after(&mut terminal, "\r\nmore");
        assert_eq!(stands(&gone), None, "{input_box}");
        assert_eq!(gone.room_for_rows(), RowsTall::of_rows(5));
        // Not by an erase, nor a taller pane, nor the command's end.
        for written in ["\x1b[H\x1b[J", "x", &ends()] {
            assert_eq!(stands(&after(&mut terminal, written)), None, "{written:?}");
        }
        terminal.resize_in_pane(size(10, 40), with_a_box(0.0, STRIP, input_box));
        assert_eq!(stands(&take(&mut terminal)), None);
        terminal.resize_in_pane(PANE, with_a_box(0.0, STRIP, input_box));
        assert_eq!(stands(&after(&mut terminal, &ours("A", ""))), DIM);
        assert_eq!(stands(&after(&mut terminal, &ours("B", ""))), OPEN);
    }
}

const fn grown(by: usize) -> PaneHeights {
    PaneHeights {
        box_grows: RowsTall::of_rows(by),
        ..with_a_box(0.0, STRIP, 1.5)
    }
}

// Of a pane of five rows, one and a half are the box's with one row.
#[test]
fn an_open_box_is_as_much_taller_as_was_said_and_less_of_the_output_is_in_view() {
    let mut terminal = pane();
    terminal.resize_in_pane(PANE, grown(0));
    let ran = [&*opens(), "ls\r\n", &start(), "1\r\n2\r\n3\r\n4\r\n"].concat();
    let _at_a_prompt = after(&mut terminal, &[&*ran, &ends(), &opens()].concat());
    for (by, tall, rows) in [
        (
            0,
            1.5,
            at([("1", -0.5), ("2", 0.5), ("3", 1.5), ("4", 2.5)]),
        ),
        (2, 3.5, at([("3", -0.5), ("4", 0.5)])),
        (1, 2.5, at([("2", -0.5), ("3", 0.5), ("4", 1.5)])),
    ] {
        terminal.resize_in_pane(PANE, grown(by));
        let now = after(&mut terminal, "\x1b[m");
        assert_eq!(
            now.input_box().map(|room| room.tall),
            Some(RowsTall::new(tall))
        );
        assert_eq!((stands(&now), shown(&now)), (OPEN, rows), "{by}");
        assert_eq!(terminal.size(), PANE, "the program has every row");
    }
    terminal.scroll(RowsUp::new(1.0));
    assert_eq!(
        shown(&take(&mut terminal)),
        at([("1", -0.5), ("2", 0.5), ("3", 1.5)]),
        "it scrolls all the same"
    );
}

fn tall_of(frame: &PaneFrame) -> RowsTall {
    frame.input_box().expect("a box").tall
}

fn is_near(one: f32, other: f32) -> bool {
    (one - other).abs() < 0.01
}

// Else a command would lose the box for good to the line it was run by, where
// its output comes before whoever holds that has heard that it is taken.
#[test]
fn a_command_runs_over_a_box_of_one_row_however_tall_its_line_was() {
    let taken = ours("R", "to=1;last=1;taken;");
    for said in [&*taken, ""] {
        let mut terminal = pane();
        terminal.resize_in_pane(PANE, grown(2));
        let _open = after(&mut terminal, &opens());
        let run = [said, "a\r\nb\r\nc\r\n", &start(), "1\r\n2\r\n3"].concat();
        let runs = after(&mut terminal, &run);
        assert_eq!((stands(&runs), tall_of(&runs)), (DIM, RowsTall::new(1.5)));
        terminal.resize_in_pane(PANE, grown(0));
        assert_eq!(terminal.latest().frame, None, "it shows no other");
        assert_eq!(stands(&after(&mut terminal, "\r\n4")), None);
    }
}

// How far down the pane the last row with this on it is.
fn down_of(frame: &PaneFrame, text: &str) -> f32 {
    let rows = shown(frame).into_iter();
    let row = rows.rev().find(|(row, _)| row == text);
    row.expect("it is in view").1
}

// A take may fall at any byte from an Enter on. The text goes at once, as
// whoever holds it hears of it, and what was printed before moves up and never
// back down.
#[test]
fn from_a_line_taken_to_its_command_what_is_above_the_box_only_goes_up() {
    let tall_pane = size(10, 20);
    let taken = ours("R", "to=1;last=1;taken;");
    let before: Vec<String> = (0..30_u8).map(|row| format!("o{row}\r\n")).collect();
    let ran = [
        &*opens(),
        "ls\r\n",
        &start(),
        &before.concat(),
        &ends(),
        &opens(),
    ]
    .concat();
    for lines in 1..=6_usize {
        let mut terminal = pane();
        terminal.resize_in_pane(tall_pane, grown(lines - 1));
        let open = after(&mut terminal, &ran);
        let mut last = down_of(&open, "o29");
        let now = after(&mut terminal, &taken);
        assert_eq!(tall_of(&now), tall_of(&open), "as it was");
        terminal.resize_in_pane(tall_pane, grown(0));
        assert_eq!(terminal.latest().frame, None, "the text goes, and no room");
        let run = ["l\r\n".repeat(lines), start(), "out".to_owned()].concat();
        for byte in run.as_bytes() {
            let _none = terminal.feed(&[*byte]);
            let down = down_of(&take(&mut terminal), "o29");
            assert!(down < last + 0.01, "{lines} lines: {last}, then {down}");
            last = down;
        }
        assert_eq!(tall_of(&after(&mut terminal, "put")), RowsTall::new(1.5));
    }
}

#[test]
fn a_box_kept_tall_for_a_line_taken_falls_at_the_next_prompt_and_in_another_pane() {
    let taken = ours("R", "to=1;last=1;taken;");
    for next in [ours("A", ""), ours("B", ""), ours("S", "")] {
        let mut terminal = pane();
        terminal.resize_in_pane(PANE, grown(2));
        let _open = after(&mut terminal, &opens());
        assert!(is_near(tall_of(&after(&mut terminal, &taken)).get(), 3.5));
        terminal.resize_in_pane(PANE, grown(0));
        let now = tall_of(&after(&mut terminal, &next));
        assert_eq!(now, RowsTall::new(1.5), "{next:?}");
    }
    let mut terminal = pane();
    terminal.resize_in_pane(PANE, grown(2));
    let _open = after(&mut terminal, &[opens(), taken].concat());
    terminal.resize_in_pane(size(10, 6), grown(0));
    assert_eq!(tall_of(&take(&mut terminal)), RowsTall::new(1.5));
}

#[test]
fn another_height_of_an_open_box_is_a_frame_once() {
    let mut terminal = pane();
    let _open = after(&mut terminal, &opens());
    terminal.resize_in_pane(PANE, grown(0));
    let _first = take(&mut terminal);
    terminal.resize_in_pane(PANE, grown(1));
    let tall = take(&mut terminal).input_box().map(|room| room.tall);
    assert_eq!(tall, Some(RowsTall::new(2.5)));
    terminal.resize_in_pane(PANE, grown(1));
    assert_eq!(terminal.latest().frame, None);
}

#[test]
fn a_pane_made_shorter_while_a_command_runs_gives_it_the_room_its_rows_need() {
    let mut terminal = pane();
    terminal.resize_in_pane(size(10, 9), with_a_box(0.0, STRIP, TALL));
    feed(
        &mut terminal,
        &[&*opens(), "ls\r\n", &start(), "1\r\n2\r\n3\r\n4"].concat(),
    );
    assert_eq!(stands(&take(&mut terminal)), DIM);
    // Six rows and a half of one: four are above it.
    terminal.resize_in_pane(size(10, 6), with_a_box(0.5, STRIP, TALL));
    assert_eq!(stands(&take(&mut terminal)), DIM);
    terminal.resize_in_pane(size(10, 6), with_a_box(0.4, STRIP, TALL));
    assert_eq!(stands(&take(&mut terminal)), None);
}

#[test]
fn the_alternate_screen_has_no_box_and_the_main_one_has_it_back_dim() {
    let mut terminal = pane();
    let run = [
        &*opens(),
        "vim\r\n",
        &start(),
        ALTERNATE,
        "1\r\n2\r\n3\r\n4\r\n5",
    ];
    let front = after(&mut terminal, &run.concat());
    assert_eq!(stands(&front), None);
    assert_eq!(front.runs()[0].rows, 0..5, "it has the whole pane");
    assert!(front.cursor().is_some());
    assert_eq!(stands(&after(&mut terminal, MAIN)), DIM);
    // It dies there, and the prompt puts the main one back.
    let _behind = after(&mut terminal, ALTERNATE);
    let next = after(&mut terminal, &[&ends(), &*opens()].concat());
    assert_eq!(stands(&next), OPEN);
    // By a job in the background, at the prompt.
    assert_eq!(stands(&after(&mut terminal, ALTERNATE)), None);
    assert_eq!(stands(&after(&mut terminal, MAIN)), OPEN);
}

// It has what it was: the prompt's rows, and its strip.
#[test]
fn a_pane_with_no_whole_row_above_the_box_and_one_told_of_none_have_none() {
    let mut terminal = pane();
    feed(&mut terminal, &[&*opens(), "typed"].concat());
    for (rows, over, input_box, stood) in [
        (3, 0.6, TALL, OPEN),
        (3, 0.4, TALL, None),
        (1, 0.0, TALL, None),
        (5, 0.0, 0.0, None),
    ] {
        terminal.resize_in_pane(size(10, rows), with_a_box(over, 0.25, input_box));
        let now = take(&mut terminal);
        assert_eq!(stands(&now), stood, "{rows} and {over}");
        assert_eq!(now.cursor().is_some(), stood.is_none(), "{rows} and {over}");
        // A pane of one row is that row's.
        let headed_there = rows > 1 && stood.is_none();
        assert_eq!(!now.strips().is_empty(), headed_there, "{rows} and {over}");
    }
}

#[test]
fn a_pane_whose_shell_sends_no_marks_has_no_box_and_no_frame_for_a_height_of_one() {
    let mut plain = Terminal::in_pane(PANE, with_a_box(0.0, STRIP, TALL), setup());
    let shown = after(&mut plain, &[&*opens(), "$ "].concat());
    assert_eq!((stands(&shown), shown.cursor().is_some()), (None, true));
    plain.resize_in_pane(PANE, with_a_box(0.0, STRIP, 1.0));
    assert_eq!(plain.latest().frame, None);
    let mut marked = pane();
    feed(&mut marked, &opens());
    let _open = marked.latest();
    marked.resize_in_pane(PANE, with_a_box(0.0, STRIP, 1.0));
    let tall = frame(&mut marked).input_box().map(|room| room.tall);
    assert_eq!(tall, Some(RowsTall::ROW));
    marked.resize(size(10, 6));
    assert_eq!(stands(&frame(&mut marked)), OPEN, "told of the size alone");
}

// `for i in 1 2` and the like: its rows are the shell's, and in view.
#[test]
fn a_line_that_goes_on_at_a_second_prompt_is_in_view_over_a_dim_box() {
    let mut terminal = pane();
    feed(&mut terminal, &[&*opens(), "for\r\n"].concat());
    let goes_on = after(&mut terminal, &[&ours("S", ""), "for> "].concat());
    assert_eq!(terminal.prompt(), Prompt::LineTaken);
    assert_eq!((stands(&goes_on), goes_on.strips().len()), (DIM, 1));
    assert_eq!(
        shown(&goes_on),
        at([("-", -1.0), ("for", 0.5), ("for>", 1.5)])
    );
    assert!(goes_on.cursor().is_some());
}

// Ctrl+C and an empty Enter leave the prompt they were at in the column;
// Ctrl+L leaves nothing over the box, and all of it a scroll away.
#[test]
fn a_prompt_that_is_left_is_in_the_column_and_a_screen_cleared_at_one_is_empty() {
    let mut terminal = pane();
    let _open = after(&mut terminal, &opens());
    let left = after(&mut terminal, &["\r\n", &*opens()].concat());
    assert_eq!((stands(&left), left.strips().len()), (OPEN, 1));
    assert_eq!(left.strips()[0].top.get().to_bits(), 0.0_f32.to_bits());
    let _more = after(&mut terminal, &["\r\n", &*opens()].concat());
    let cleared = after(&mut terminal, "\x1b[H\x1b[2J\r\x1b[J");
    assert_eq!((stands(&cleared), shown(&cleared)), (OPEN, vec![]));
    terminal.scroll(RowsUp::new(100.0));
    assert_eq!(
        take(&mut terminal).strips().len(),
        2 - 1,
        "the first of them"
    );
}

#[test]
fn a_view_scrolled_keeps_its_place_while_the_box_opens_and_goes() {
    let mut terminal = pane();
    let nine = "1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n8\r\n9\r\n";
    let ran = [&*opens(), "ls\r\n", &start(), nine, &ends(), &opens()].concat();
    let rest = after(&mut terminal, &ran);
    assert_eq!(shown(&rest), at([("7", -0.5), ("8", 0.5), ("9", 1.5)]));
    terminal.scroll(RowsUp::new(3.0));
    let scrolled = take(&mut terminal);
    assert_eq!(shown(&scrolled), at([("4", -0.5), ("5", 0.5), ("6", 1.5)]));
    let run = ["ls\r\n", &start(), nine].concat();
    let gone = after(&mut terminal, &run);
    assert_eq!(stands(&gone), None);
    assert_eq!(
        shown(&gone)[..3],
        at([("4", -0.5), ("5", 0.5), ("6", 1.5)])[..]
    );
    assert_eq!(
        gone.runs()[0].rows,
        0..6,
        "the same place, and more under it"
    );
}

// What a pane with the box shows is what one that much shorter would, of
// all but the open prompt's strip, and its rows where nothing is on them.
#[test]
fn every_row_is_once_above_the_box_in_a_pane_scrolled_through() {
    for seed in 0..SEEDS {
        let mut dice = Dice::new(seed);
        let strip = HEIGHTS[dice.roll(HEIGHTS.len())];
        let (mut terminal, rows, tall) = any_commands(&mut dice, strip);
        let input_box = 1.0 + f32::from(u8::try_from(dice.roll(30)).expect("under 30")) / 10.0;
        let pane = terminal.size();
        let over = tall - f32::from(pane.rows);
        let is_blank = dice.roll(2) == 0;
        if is_blank {
            feed(&mut terminal, &[&start(), &*ends(), &opens()].concat());
        }
        terminal.resize_in_pane(pane, with_a_box(over, strip, input_box));
        let (mut column, mut foot) = column_of(rows, strip);
        let room = tall - input_box;
        let has_a_box = room >= 1.0;
        let mut now = take(&mut terminal);
        assert_eq!(
            stands(&now).is_some(),
            has_a_box,
            "seed {seed}: a box of {input_box} in {tall}"
        );
        if !has_a_box {
            continue;
        }
        if !is_blank {
            let last = column.iter().rposition(|(row, _)| row.is_none());
            let last = last.expect("each prompt has a strip");
            column.remove(last);
            for (_, down) in &mut column[last..] {
                *down -= strip;
            }
            foot -= strip;
        }
        let blank = (room - foot).max(0.0);
        let mut from = (foot - room).max(0.0);
        loop {
            let shown = laid(&now);
            let said = format!("seed {seed}: a box of {input_box}, {from} down in {tall}");
            are_alike(shown, &seen_from(&column, from - blank, room, strip), &said);
            if from <= 0.0 {
                break;
            }
            terminal.scroll(RowsUp::new(1.75));
            from = (from - 1.75).max(0.0);
            now = take(&mut terminal);
        }
    }
}

// A take may fall anywhere: at each byte from one prompt to the next there
// is a box, and never a strip or a row of a prompt that is not left yet.
#[test]
fn a_box_comes_with_its_prompt_and_nothing_of_that_is_seen_above_it() {
    for before in ["", "1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n"] {
        let mut terminal = pane();
        feed(
            &mut terminal,
            &[&*opens(), "ls\r\n", &start(), before, &ends()].concat(),
        );
        let ended = take(&mut terminal);
        for byte in opens().as_bytes() {
            assert_eq!(terminal.feed(&[*byte]), b"");
            let now = take(&mut terminal);
            assert_eq!(now.strips().len(), ended.strips().len(), "{before:?}");
        }
        assert_eq!(stands(&after(&mut terminal, "\x1b[m")), OPEN);
    }
    let mut missed = pane();
    let open = after(&mut missed, &ours("B", ""));
    assert_eq!((stands(&open), open.strips()), (OPEN, &[][..]), "no start");
}

#[test]
fn a_long_line_and_what_is_above_it_never_cost_a_command_the_box() {
    let mut terminal = pane();
    let above = "motd\r\n".repeat(4);
    let _open = after(&mut terminal, &[&*above, &opens()].concat());
    let long = "0123456789".repeat(4);
    for written in [
        &*ours("R", "to=1;last=1;taken;"),
        "\r\n[1] done\r\n",
        &long,
        "\r\n",
        &start(),
        "1\r\n",
        "2",
        &ends(),
    ] {
        assert_eq!(stands(&after(&mut terminal, written)), DIM, "{written:?}");
    }
    // All it wrote is the shell's once it ended, and no command's.
    let hooks = after(&mut terminal, &"hook\r\n".repeat(9));
    assert_eq!(stands(&hooks), DIM);
}

#[test]
fn a_line_on_the_shells_own_rows_taller_than_the_room_has_its_foot_above_the_box() {
    let mut terminal = pane();
    let _open = after(&mut terminal, &opens());
    let tall = after(&mut terminal, "0123456789abcdefghijABCDEFGHIJz");
    assert_eq!(stands(&tall), OPEN);
    assert_eq!(
        shown(&tall),
        at([("abcdefghij", -0.5), ("ABCDEFGHIJ", 0.5), ("z", 1.5)])
    );
    terminal.scroll(RowsUp::new(100.0));
    let top = take(&mut terminal);
    assert_eq!(shown(&top)[0], ("0123456789".to_owned(), 0.0));
}

#[test]
fn a_prompts_row_of_colored_spaces_is_not_an_empty_one() {
    let mut terminal = pane();
    let _open = after(&mut terminal, &opens());
    assert_eq!(after(&mut terminal, "   ").rows(), []);
    let colored = after(&mut terminal, "\r\x1b[41m   \x1b[m\r\n");
    assert_eq!(colored.rows()[0].cells().len(), 3);
    let run = [
        &*opens(),
        "x\r\n",
        &start(),
        "1\r\n2\r\n\x1b[41m \x1b[m\x1b[H",
    ]
    .concat();
    let gone = after(&mut terminal, &run);
    assert_eq!(stands(&gone), None, "nor one of a command's");
}
