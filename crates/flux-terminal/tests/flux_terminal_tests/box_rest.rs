// What a pane shows stands on the box at its foot, with the blank above it.

use flux_cells::Row;
use flux_math::{GridSize, PaneHeights, RowsTall, RowsUp};
use flux_paneframe::PaneFrame;
use flux_terminal::Terminal;

use crate::generated::SEEDS;
use crate::helpers::{Dice, setup, size};
use crate::input_box::{after, ends, opens, stands, take, with_a_box};
use crate::marks::{nonce, ours};
use crate::strips::{HEIGHTS, Laid, are_alike, at, feed, laid, seen_from, shown, start};

// Seven rows and a half of its ten are above the box.
const PANE: GridSize = size(10, 10);
const STRIP: f32 = 1.5;
const TALL: f32 = 2.5;
const ROOM: f32 = 7.5;
const CTRL_L: &str = "\x1b[H\x1b[2J\r\x1b[J";
const MANY: f32 = 10_000.0;

const fn heights(grows: usize) -> PaneHeights {
    PaneHeights {
        box_grows: RowsTall::of_rows(grows),
        ..with_a_box(0.0, STRIP, TALL)
    }
}

fn pane() -> Terminal {
    Terminal::in_pane(PANE, heights(0), setup().with_nonce(nonce()))
}

fn numbered(rows: usize) -> String {
    let printed: Vec<String> = (1..=rows).map(|row| format!("{row}\r\n")).collect();
    printed.concat()
}

// Typed at a prompt that is open, and the next one after it.
fn ran(rows: usize) -> String {
    let printed = numbered(rows);
    ["cmd\r\n", &start(), &printed, &ends(), &opens()].concat()
}

fn at_a_prompt_after(rows: usize) -> Terminal {
    let mut terminal = pane();
    feed(&mut terminal, &[opens(), ran(rows)].concat());
    terminal
}

fn scrolled(terminal: &mut Terminal, by: f32) -> Vec<(String, f32)> {
    terminal.scroll(RowsUp::new(by));
    shown(&take(terminal))
}

fn foot_of(frame: &PaneFrame) -> f32 {
    laid(frame).last().map_or(0.0, |(_, down)| down + 1.0)
}

#[test]
fn what_a_shell_says_first_is_at_the_top_until_its_prompt_brings_it_down_to_the_box() {
    let mut terminal = pane();
    let first = after(&mut terminal, "motd\r\nmore\r\n");
    assert_eq!(shown(&first), at([("motd", 0.0), ("more", 1.0)]));
    let open = after(&mut terminal, &opens());
    assert_eq!(shown(&open), at([("motd", 5.5), ("more", 6.5)]));
    terminal.scroll(RowsUp::new(MANY));
    assert_eq!(terminal.latest().frame, None, "nothing is above the blank");
}

#[test]
fn output_grows_up_from_the_box_a_row_at_a_time_and_goes_off_the_top_once_it_is_past_the_room() {
    let mut terminal = pane();
    let _open = after(&mut terminal, &opens());
    let begun = after(&mut terminal, &["cmd\r\n", &*start()].concat());
    // The last row is its cursor's.
    assert_eq!(shown(&begun), at([("-", 4.0), ("cmd", 5.5)]));
    for (row, strip) in [("1", 3.0), ("2", 2.0), ("3", 1.0), ("4", 0.0), ("5", -1.0)] {
        let now = after(&mut terminal, &format!("{row}\r\n"));
        let shown = shown(&now);
        assert_eq!(shown[0], ("-".to_owned(), strip), "{row}");
        assert_eq!(shown.last(), Some(&(row.to_owned(), 5.5)));
        assert_eq!(foot_of(&now).to_bits(), ROOM.to_bits());
    }
}

// The box's room is its own, so what had gone off the top comes back into view.
#[test]
fn a_command_that_comes_to_need_the_whole_pane_starts_at_its_top_and_fills_it() {
    let mut terminal = pane();
    feed(&mut terminal, &opens());
    let last = after(&mut terminal, &[start(), numbered(6)].concat());
    assert!(stands(&last).is_some());
    assert_eq!(shown(&last)[..2], at([("-", -1.0), ("1", 0.5)]));
    let whole = after(&mut terminal, "7\r\n");
    assert_eq!((stands(&whole), whole.blank()), (None, None));
    assert_eq!(shown(&whole)[..2], at([("-", 0.0), ("1", 1.5)]));
    let erased = after(&mut terminal, "\x1b[H\x1b[Jx");
    assert_eq!(
        shown(&erased),
        at([("-", 0.0), ("x", 1.5)]),
        "as in any pane"
    );
}

#[test]
fn a_box_that_grows_takes_the_blank_first_and_gives_it_back() {
    let mut terminal = at_a_prompt_after(3);
    let with = |grows: usize, its: &mut Terminal| {
        its.resize_in_pane(PANE, heights(grows));
        shown(&after(its, "\x1b[m"))
    };
    let rows = |strip: f32| {
        at([
            ("-", strip),
            ("cmd", strip + 1.5),
            ("1", strip + 2.5),
            ("2", strip + 3.5),
            ("3", strip + 4.5),
        ])
    };
    assert_eq!(with(0, &mut terminal), rows(2.0));
    assert_eq!(with(1, &mut terminal), rows(1.0));
    assert_eq!(with(3, &mut terminal), rows(-1.0));
    assert_eq!(with(0, &mut terminal), rows(2.0));
}

#[test]
fn a_cleared_pane_stays_cleared_and_what_was_there_comes_down_over_the_blank() {
    let mut terminal = at_a_prompt_after(3);
    assert_eq!(shown(&after(&mut terminal, CTRL_L)), []);
    // The prompt that was cleared is above: its row, and over that its strip.
    assert_eq!(scrolled(&mut terminal, 2.0), at([("-", -0.5)]));
    assert_eq!(scrolled(&mut terminal, 1.5), at([("3", 0.0), ("-", 1.0)]));
    let one = after(&mut terminal, &ran(1));
    // The view keeps its place, and the blank under it is less.
    let row = one.blank().map(|blank| (blank.above_row, blank.foot.get()));
    assert_eq!(row, Some((2, 7.5)), "the blank is four rows, to the foot");
    assert_eq!(shown(&one), at([("3", 0.0), ("-", 1.0)]));
    assert_eq!(
        scrolled(&mut terminal, -1.0),
        at([("-", 0.0), ("", 1.5), ("-", 6.5)])
    );
    let rest = at([("-", 4.0), ("cmd", 5.5), ("1", 6.5)]);
    assert_eq!(scrolled(&mut terminal, -100.0), rest);
    terminal.scroll(RowsUp::new(-1.0));
    assert_eq!(terminal.latest().frame, None, "it is at rest");
}

#[test]
fn down_from_what_was_cleared_a_view_with_nothing_over_the_box_comes_to_rest() {
    let mut terminal = at_a_prompt_after(3);
    let _cleared = after(&mut terminal, CTRL_L);
    for by in [1.0, 0.25, 4.0] {
        terminal.scroll(RowsUp::new(by));
        assert_ne!(take(&mut terminal).rows(), []);
        terminal.scroll(RowsUp::new(-by));
        assert_eq!(take(&mut terminal).rows(), [], "{by}");
    }
    let next = after(&mut terminal, &ran(1));
    assert_eq!(shown(&next)[0], ("-".to_owned(), 4.0), "so it follows");
}

#[test]
fn in_a_pane_of_another_size_it_stands_on_the_box_there() {
    let mut terminal = at_a_prompt_after(3);
    for (rows, over, strip) in [(14, 0.0, 6.0), (10, 0.25, 2.25), (7, 0.0, -1.0)] {
        terminal.resize_in_pane(size(10, rows), with_a_box(over, STRIP, TALL));
        let now = shown(&take(&mut terminal));
        assert_eq!(now[0], ("-".to_owned(), strip), "{rows} and {over}");
    }
}

#[test]
fn a_pane_with_no_box_has_its_output_at_its_top() {
    let mut plain = Terminal::in_pane(PANE, heights(0), setup());
    let rows = after(&mut plain, &[&*opens(), "a\r\nb"].concat());
    assert_eq!(shown(&rows), at([("a", 0.0), ("b", 1.0)]));
    let mut marked = pane();
    let front = after(
        &mut marked,
        &[&*opens(), "vim\r\n", &start(), "\x1b[?1049h\x1b[Hvim"].concat(),
    );
    assert_eq!(shown(&front), at([("vim", 0.0)]));
    let back = after(&mut marked, "\x1b[?1049l");
    assert_eq!(shown(&back)[0], ("-".to_owned(), 4.0));
}

#[test]
fn the_lines_typed_at_prompts_are_told_from_what_was_printed() {
    let mut terminal = pane();
    let typed = |frame: &PaneFrame| {
        let rows = frame.rows().iter().enumerate();
        let typed = rows.filter(|(index, _)| frame.is_typed(*index));
        typed
            .map(|(_, row)| row.cells().iter().map(|cell| cell.character()).collect())
            .collect::<Vec<String>>()
    };
    feed(&mut terminal, &["motd\r\n", &*opens()].concat());
    // On the screen, as it is taken; and once its command runs.
    let long = "0123456789ab";
    let taken = ours("R", "to=1;last=1;taken;");
    let echoed = after(&mut terminal, &[&*taken, long].concat());
    assert_eq!(typed(&echoed), ["0123456789", "ab"]);
    let runs = after(&mut terminal, &["\r\n", &*start(), "1\r\n2"].concat());
    assert_eq!(typed(&runs), ["0123456789", "ab"]);
    let ended = after(&mut terminal, &[&*ends(), "hook\r\n", &opens()].concat());
    assert_eq!(typed(&ended), ["0123456789", "ab"]);
    let left = after(&mut terminal, &["^C\r\n", &*opens(), &ran(1)].concat());
    assert_eq!(typed(&left), ["^C", "cmd"]);
}

// All that a pane was told, in one with no box that is tall enough for it:
// what is under the floor and what is over it, each from its own top, and how
// tall that is.
fn whole(terminal: &mut Terminal, columns: u16, strip: f32) -> [(Laid, f32); 2] {
    terminal.resize_in_pane(size(columns, 200), with_a_box(0.0, strip, 0.0));
    let written = |frame: &PaneFrame| {
        let mut rows = laid(frame);
        let is_empty = |(row, _): &mut (Option<Row>, f32)| {
            row.as_ref().is_some_and(|row| row.cells().is_empty())
        };
        while rows.pop_if(is_empty).is_some() {}
        rows
    };
    let mut over = written(&take(terminal));
    let open = over.pop();
    assert_eq!(open.map(|(row, _)| row), Some(None), "the box heads it");
    let foot = |laid: &Laid| laid.last().map_or(0.0, |(_, down)| down + 1.0);
    let over_tall = foot(&over);
    terminal.scroll(RowsUp::new(MANY));
    let Some(top) = terminal.latest().frame else {
        return [(Laid::new(), 0.0), (over, over_tall)];
    };
    let mut under = written(&top);
    let _open = under.pop();
    let floor = under.len() - over.len();
    let first_over = under.split_off(floor);
    let tall = first_over.first().map_or_else(
        || {
            let last = under.last().map(|(row, down)| (row.is_none(), *down));
            last.map_or(0.0, |(is_strip, down)| {
                down + if is_strip { strip } else { 1.0 }
            })
        },
        |(_, down)| *down,
    );
    [(under, tall), (over, over_tall)]
}

fn tenth(dice: &mut Dice) -> f32 {
    f32::from(u8::try_from(dice.roll(10)).expect("a digit")) / 10.0
}

// A pane scrolled from its rest to its top and back by any fractions, after
// any commands with a clear among them or none: every row and strip is once,
// in order, and there is no gap between two but the blank.
#[test]
fn every_row_is_once_over_the_box_with_no_gap_but_the_blank() {
    let mut blanks = [0_usize; 2];
    for seed in 0..SEEDS {
        let mut dice = Dice::new(seed);
        let strip = HEIGHTS[dice.roll(HEIGHTS.len())];
        let (over, box_part) = (tenth(&mut dice), tenth(&mut dice));
        let input_box = 1.5 + box_part;
        let rows = u16::try_from(6 + dice.roll(30)).expect("few rows");
        let (columns, grid) = (10, size(10, rows));
        let heights = with_a_box(over, strip, input_box);
        let mut two = [heights; 2]
            .map(|heights| Terminal::in_pane(grid, heights, setup().with_nonce(nonce())));
        let mut told = opens();
        for _ in 0..dice.roll(4) {
            told.push_str(&ran(dice.roll(9)));
        }
        if dice.roll(3) > 0 {
            told.push_str(CTRL_L);
        }
        for _ in 0..dice.roll(4) {
            told.push_str(&ran(dice.roll(9)));
        }
        let [pane, all] = &mut two;
        feed(pane, &told);
        feed(all, &told);
        let [(under, under_tall), (above, tall)] = whole(all, columns, strip);
        let room = f32::from(rows) + over - input_box;
        let blank = (room - tall).max(0.0);
        blanks[usize::from(blank > 0.0 && !under.is_empty())] += 1;
        let mut column = under;
        column.extend(
            above
                .into_iter()
                .map(|(row, down)| (row, under_tall + blank + down)),
        );
        let rest = under_tall + blank + tall - room;
        let mut from = rest;
        let check = |down: f32, seen: &PaneFrame| {
            let said = format!("seed {seed}: {down} down, at rest {rest}, in a room of {room}");
            are_alike(laid(seen), &seen_from(&column, down, room, strip), &said);
        };
        check(from, &take(pane));
        for (up, end) in [(1.0, 0.0), (-1.0, rest)] {
            loop {
                if (from - end).abs() < 0.002 {
                    break;
                }
                let hundredths = u8::try_from(1 + dice.roll(250)).expect("under 251");
                let by = up * f32::from(hundredths) / 100.0;
                pane.scroll(RowsUp::new(by));
                from = (from - by).clamp(0.0, rest);
                check(from, &take(pane));
            }
        }
        pane.scroll(RowsUp::new(-1.0));
        assert_eq!(pane.latest().frame, None, "seed {seed}: it is at rest");
    }
    assert!(blanks.iter().all(|count| *count > 50), "{blanks:?}");
}
