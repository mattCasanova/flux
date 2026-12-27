use flux_blocks::{
    BlockId, BranchTold, Changed, ChangesTold, Column, Command, CommandLine, End, Headed,
    HiddenBytes, Run, Scrollback, ViewTop,
};
use flux_cells::Row;
use flux_math::{RowsDown, RowsTall, RowsUp};

use crate::helpers::Dice;

const HEIGHTS: [f32; 3] = [0.5, 4.0 / 3.0, 2.0];
const ENDED: End = End::Known {
    exit_code: 0,
    ran_for: None,
};

fn rows(texts: &[&str]) -> Vec<Row> {
    texts.iter().map(|text| Row::from(*text)).collect()
}

fn hidden(text: &str) -> HiddenBytes {
    text.as_bytes().to_vec().into()
}

fn line(text: &str) -> CommandLine {
    CommandLine::Said(hidden(text))
}

// A row of no prompt; `$a`, which printed two lines; `$b`, left with
// Ctrl+C; one that wrote nothing, nor did what ran at it; and one that
// is on the screen still.
fn kept(budget: usize) -> Scrollback {
    let mut kept = Scrollback::new(budget);
    kept.keep(&rows(&["hi"]));
    kept.start_prompt(0, Some(hidden("/a")));
    kept.start(&rows(&["$a"]), line("a"), None);
    kept.end(&rows(&["1", "2"]), ENDED);
    kept.start_prompt(0, None);
    kept.keep(&rows(&["$b"]));
    kept.start_prompt(0, None);
    kept.start(&[], line("nothing"), None);
    kept.end(&[], ENDED);
    kept.start_prompt(0, Some(hidden("/c")));
    kept
}

const ON_SCREEN: [&str; 2] = ["$c", "x"];
// With `-` for each strip.
const ALL: [&str; 11] = ["hi", "-", "$a", "1", "2", "-", "$b", "-", "-", "$c", "x"];

// What a view shows, top first, each with how far down it is.
fn shown(column: &Column<'_>, top: ViewTop, tall: usize, strip: f32) -> Vec<(String, f32)> {
    let (rows, off, strips) = column.in_view(top, RowsTall::of_rows(tall)).into_parts();
    let mut strips = strips.into_iter().peekable();
    let mut down = -off.get();
    let mut shown = Vec::new();
    for index in 0..=rows.len() {
        while let Some(next) = strips.next_if(|next| next.above_row == index) {
            shown.push(("-".to_owned(), next.top.get()));
            down = next.top.get() + strip;
        }
        if let Some(row) = rows.get(index) {
            let text = row.cells().iter().map(|cell| cell.character()).collect();
            shown.push((text, down));
            down += 1.0;
        }
    }
    assert_eq!(strips.next(), None);
    shown
}

// The same, worked out from how tall everything above is.
fn expected(from: f32, tall: usize, strip: f32) -> Vec<(String, f32)> {
    let foot = RowsDown::of_rows(tall).get();
    let mut down = -from;
    let mut expected = Vec::new();
    for name in ALL {
        let next = down + if name == "-" { strip } else { 1.0 };
        if next > 0.001 && down < foot - 0.001 {
            expected.push((name.to_owned(), down));
        }
        down = next;
    }
    expected
}

fn are_alike(shown: &[(String, f32)], expected: &[(String, f32)], said: &str) {
    assert_eq!(
        shown.len(),
        expected.len(),
        "{said}: {shown:?} {expected:?}"
    );
    for ((name, down), (theirs, at)) in shown.iter().zip(expected) {
        assert_eq!(name, theirs, "{said}");
        assert!((down - at).abs() < 0.001, "{said}: {name} at {down}, {at}");
    }
}

#[test]
fn a_view_goes_through_rows_and_strips_by_fractions_and_back_to_where_it_began() {
    let kept = kept(100);
    let under = rows(&ON_SCREEN);
    for strip in HEIGHTS {
        let column = kept.column(&under, 80).with_strips(RowsTall::new(strip));
        let first = column.top_of_last(RowsTall::of_rows(100));
        let last = 6.0 + 4.0 * strip;
        let mut dice = Dice::new(20_261_224);
        let mut top = first;
        let mut from = 0.0;
        for _ in 0_u8..200 {
            let tenths = u8::try_from(dice.roll(60)).expect("under 60");
            let to: f32 = from + f32::from(tenths) / 10.0 - 3.0;
            top = column.moved(top, RowsUp::new(from - to)).unwrap_or(top);
            from = to.clamp(0.0, last);
            let said = format!("strips of {strip}, {from} down");
            are_alike(
                &shown(&column, top, 3, strip),
                &expected(from, 3, strip),
                &said,
            );
        }
        let back = column.moved(top, RowsUp::new(from)).unwrap_or(top);
        assert_eq!(back, first, "strips of {strip}");
        assert_eq!(column.moved(first, RowsUp::new(1.0)), None);
    }
}

#[test]
fn a_view_at_the_columns_foot_may_begin_part_way_down_a_strip() {
    let kept = kept(100);
    let under = rows(&ON_SCREEN);
    for strip in HEIGHTS {
        let column = kept.column(&under, 80).with_strips(RowsTall::new(strip));
        let all = 7.0 + 4.0 * strip;
        for tall in 1_u8..12 {
            let from = (all - f32::from(tall)).max(0.0);
            let tall = usize::from(tall);
            are_alike(
                &shown(&column, column.rest(RowsTall::of_rows(tall)), tall, strip),
                &expected(from, tall, strip),
                &format!("strips of {strip}, {tall} rows"),
            );
        }
    }
}

#[test]
fn a_strip_is_the_first_thing_of_a_column_and_the_last_where_nothing_is_written_at_it() {
    let mut only = Scrollback::new(100);
    only.start_prompt(0, None);
    let column = only.column(&[], 80).with_strips(RowsTall::new(1.5));
    let top = column.top_of_last(RowsTall::of_rows(10));
    assert_eq!(shown(&column, top, 10, 1.5), [("-".to_owned(), 0.0)]);
    assert_eq!(column.moved(top, RowsUp::new(3.0)), None);
    assert_eq!(column.moved(top, RowsUp::new(-3.0)), None);
    assert_eq!(column.rest(RowsTall::of_rows(10)), top);
}

#[test]
fn a_prompt_headed_elsewhere_has_no_strip_and_a_view_that_began_in_it_begins_at_its_row() {
    let mut kept = Scrollback::new(100);
    kept.start_prompt(0, None);
    kept.keep(&rows(&["a"]));
    kept.start_prompt(0, None);
    let last = kept.newest_prompt().map(|prompt| prompt.block);
    let under = rows(&["b"]);
    let tall = RowsTall::new(1.5);
    let with_all = kept.column(&under, 80).with_strips(tall);
    let but_one = kept.column(&under, 80).with_strips(tall).but_for(last);
    let at = |texts: &[(&str, f32)]| -> Vec<(String, f32)> {
        let owned = texts.iter().map(|(text, down)| ((*text).to_owned(), *down));
        owned.collect()
    };
    let top = with_all.rest(RowsTall::of_rows(10));
    let all = at(&[("-", 0.0), ("a", 1.5), ("-", 2.5), ("b", 4.0)]);
    assert_eq!(shown(&with_all, top, 10, 1.5), all);
    let but_its_own = at(&[("-", 0.0), ("a", 1.5), ("b", 2.5)]);
    assert_eq!(shown(&but_one, top, 10, 1.5), but_its_own);
    let in_the_strip = with_all.top_of_last(RowsTall::of_rows(2));
    assert_eq!(shown(&with_all, in_the_strip, 2, 1.5)[0].0, "-");
    assert_eq!(shown(&but_one, in_the_strip, 2, 1.5), at(&[("b", 0.0)]));
}

fn headed(kept: &Scrollback) -> Vec<Headed> {
    let column = kept.column(&[], 80).with_strips(RowsTall::ROW);
    let (_, _, strips) = column
        .in_view(
            column.top_of_last(RowsTall::of_rows(100)),
            RowsTall::of_rows(100),
        )
        .into_parts();
    strips.into_iter().map(|strip| strip.heads).collect()
}

#[test]
fn a_strip_says_the_prompts_folder_and_what_was_started_at_it_and_how_that_ended() {
    let mut kept = kept(100);
    let before = headed(&kept);
    let runs = |heads: &Headed| heads.command.as_ref().map(Command::run);
    let ended = Some(Run::Ended(ENDED));
    assert_eq!(
        before.iter().map(runs).collect::<Vec<_>>(),
        [ended, None, ended, None]
    );
    assert_eq!(before[0].prompt.folder, Some(hidden("/a")));
    assert_eq!(before[3].prompt.folder, Some(hidden("/c")));
    assert!(before.is_sorted_by(|one, next| one.prompt.block < next.prompt.block));
    kept.start(&rows(&["$c"]), line("c"), None);
    let running = headed(&kept);
    assert_eq!(
        running[3].prompt.block, before[3].prompt.block,
        "the same strip"
    );
    assert_eq!(runs(&running[3]), Some(Run::Running));
    let started = running[3].command.as_ref().map(Command::line);
    assert_eq!(started, Some(&line("c")));
}

fn branches(kept: &Scrollback) -> Vec<Option<String>> {
    let text = |name: &HiddenBytes| String::from_utf8_lossy(name.as_bytes()).into_owned();
    let of = |heads: Headed| heads.prompt.branch.as_ref().map(text);
    headed(kept).into_iter().map(of).collect()
}

fn prompt_in(kept: &mut Scrollback, folder: &str, lines_above: usize) -> BlockId {
    kept.start_prompt(lines_above, Some(hidden(folder)));
    kept.newest_prompt().expect("a prompt").block
}

fn told(prompt: BlockId, folder: &str, branch: Option<&str>) -> BranchTold {
    BranchTold {
        prompt,
        folder: hidden(folder),
        branch: branch.map(hidden),
    }
}

fn some<const N: usize>(names: [&str; N]) -> Vec<Option<String>> {
    names.map(|name| Some(name.to_owned())).to_vec()
}

#[test]
fn a_prompt_has_the_branch_of_the_one_before_in_its_folder_until_it_is_told_its_own() {
    let mut kept = Scrollback::new(100);
    let first = prompt_in(&mut kept, "/a", 0);
    assert_eq!(branches(&kept), [None]);
    assert!(kept.branch_is(told(first, "/a", Some("main"))));
    assert!(!kept.branch_is(told(first, "/a", Some("main"))), "the same");
    kept.start(&rows(&["$git checkout x"]), line("git"), None);
    kept.end(&[], ENDED);
    let second = prompt_in(&mut kept, "/a", 0);
    assert_eq!(branches(&kept), some(["main", "main"]));
    assert!(kept.branch_is(told(second, "/a", Some("x"))));
    assert_eq!(
        branches(&kept),
        some(["main", "x"]),
        "the first keeps its own"
    );
    let newest = kept.newest_prompt().expect("a prompt");
    assert_eq!(newest.branch, Some(hidden("x")));

    kept.keep(&rows(&["$"]));
    let elsewhere = prompt_in(&mut kept, "/b", 0);
    assert_eq!(kept.newest_prompt().expect("a prompt").branch, None);
    assert!(
        !kept.branch_is(told(elsewhere, "/b", None)),
        "in no repository"
    );
    assert!(kept.branch_is(told(first, "/a", Some("late"))));
    let late = [some(["late", "x"]), vec![None]].concat();
    assert_eq!(branches(&kept), late, "to its own and no other");
}

#[test]
fn a_prompt_drawn_again_keeps_its_branch_and_one_that_has_gone_takes_none() {
    let mut kept = Scrollback::new(100);
    let drawn = prompt_in(&mut kept, "/a", 0);
    assert!(kept.branch_is(told(drawn, "/a", Some("main"))));
    assert_eq!(prompt_in(&mut kept, "/a", 0), drawn, "made anew");
    assert_eq!(branches(&kept), some(["main"]));
    kept.prompt_is_at(2);
    let moved = kept.newest_prompt().expect("a prompt");
    assert_eq!((moved.block, moved.branch), (drawn, Some(hidden("main"))));
    let command = {
        kept.start(&[], line("a"), None);
        kept.running().expect("it runs").block
    };
    assert!(
        !kept.branch_is(told(command, "/a", Some("x"))),
        "no prompt's"
    );
    kept.end(&rows(&["1"]), ENDED);
    kept.wipe();
    assert!(!kept.branch_is(told(drawn, "/a", Some("x"))));
    assert_eq!(kept.newest_prompt(), None);
}

fn runs_and_ends(kept: &mut Scrollback) {
    kept.start(&rows(&["$"]), line("x"), None);
    kept.end(&[], ENDED);
}

#[test]
fn a_prompt_never_told_its_branch_has_none_once_the_next_has_started() {
    let mut kept = Scrollback::new(100);
    let first = prompt_in(&mut kept, "/a", 0);
    let _drawn = kept.branch_is(told(first, "/a", Some("main")));
    runs_and_ends(&mut kept);
    let second = prompt_in(&mut kept, "/a", 0);
    assert_eq!(branches(&kept), some(["main", "main"]), "a guess");
    runs_and_ends(&mut kept);
    let third = prompt_in(&mut kept, "/a", 0);
    let main = || Some("main".to_owned());
    assert_eq!(
        branches(&kept),
        [main(), None, None],
        "of what was told alone"
    );
    assert!(kept.branch_is(told(third, "/a", Some("x"))));
    assert!(kept.branch_is(told(second, "/a", Some("main"))), "late");
    assert_eq!(branches(&kept), some(["main", "main", "x"]));
}

#[test]
fn a_guess_that_is_told_to_be_right_shows_nothing_new_and_stays() {
    let mut kept = Scrollback::new(100);
    let first = prompt_in(&mut kept, "/a", 0);
    let _drawn = kept.branch_is(told(first, "/a", Some("main")));
    runs_and_ends(&mut kept);
    let second = prompt_in(&mut kept, "/a", 0);
    assert!(!kept.branch_is(told(second, "/a", Some("main"))));
    runs_and_ends(&mut kept);
    let _third = prompt_in(&mut kept, "/a", 0);
    assert_eq!(branches(&kept), some(["main", "main", "main"]));
}

#[test]
fn a_prompt_drawn_again_in_another_folder_takes_no_branch_of_the_first() {
    let mut kept = Scrollback::new(100);
    let drawn = prompt_in(&mut kept, "/a", 0);
    let _drawn = kept.branch_is(told(drawn, "/a", Some("main")));
    assert_eq!(prompt_in(&mut kept, "/b", 0), drawn, "the same block");
    assert_eq!(branches(&kept), [None]);
    assert!(!kept.branch_is(told(drawn, "/a", Some("main"))));
    assert_eq!(branches(&kept), [None]);
    assert!(kept.branch_is(told(drawn, "/b", Some("x"))));
    assert_eq!(branches(&kept), some(["x"]));
}

// A strip stands above what is left of its prompt and its command, and
// goes with the last of it.
#[test]
fn a_view_in_a_strip_stays_there_as_the_oldest_lines_go_and_until_its_own_does() {
    let strip = 2.0;
    let mut kept = kept(5);
    let at_b = {
        let column = kept.column(&[], 80).with_strips(RowsTall::new(strip));
        let top = column
            .moved(
                column.top_of_last(RowsTall::of_rows(100)),
                RowsUp::new(-7.5),
            )
            .expect("there is as much");
        assert_eq!(
            shown(&column, top, 1, strip),
            [("-".to_owned(), -1.5), ("$b".to_owned(), 0.5)]
        );
        top
    };
    for (budget, first) in [(1, ("-", -1.5)), (0, ("-", 0.0))] {
        kept.set_budget(budget);
        let column = kept.column(&[], 80).with_strips(RowsTall::new(strip));
        let view = shown(&column, at_b, 1, strip);
        assert_eq!(view[0], (first.0.to_owned(), first.1), "{budget} kept");
    }
    kept.set_budget(100);
    kept.start(&rows(&["$c", "more"]), line("c"), None);
    kept.set_budget(1);
    let left = headed(&kept);
    assert_eq!(left.len(), 1, "the first of its two lines has gone");
    kept.keep(&rows(&["1", "2", "3"]));
    kept.end(&rows(&["4"]), ENDED);
    let ended = headed(&kept);
    assert_eq!(ended.len(), 1, "and all but the last its command printed");
    assert_eq!(ended[0].prompt.block, left[0].prompt.block);
    assert_eq!(ended[0].prompt.folder, Some(hidden("/c")));
    kept.start_prompt(0, None);
    kept.keep(&rows(&["$"]));
    let next = headed(&kept);
    assert_eq!(next.len(), 1);
    assert_ne!(next[0].prompt.block, left[0].prompt.block);
}

// What a command prints on, once it has cleared the screen or the lines
// kept, is not under a header the clear took away.
#[test]
fn a_command_that_clears_the_screen_has_no_strip_over_the_floor() {
    for wipes in [true, false] {
        let mut kept = kept(3);
        kept.start(&rows(&["$c"]), line("c"), None);
        kept.floor_here();
        if wipes {
            kept.wipe();
        }
        for text in ["1", "2", "3", "4", "5"] {
            kept.keep(&rows(&[text]));
        }
        let column = kept.column(&[], 80).with_strips(RowsTall::ROW);
        let (_, _, strips) = column
            .in_view(column.rest(RowsTall::of_rows(9)), RowsTall::of_rows(9))
            .into_parts();
        assert_eq!(strips, [], "wiped: {wipes}");
        assert!(kept.running().is_some());
    }
}

#[test]
fn a_prompt_on_a_screen_cleared_or_wiped_has_its_strip_over_the_floor() {
    let under = rows(&["$"]);
    let mut kept = kept(100);
    let at_rest = |of: &Scrollback| {
        let column = of.column(&under, 80).with_strips(RowsTall::new(1.5));
        shown(&column, column.rest(RowsTall::of_rows(5)), 5, 1.5)
    };
    let alone = [("-".to_owned(), 0.0), ("$".to_owned(), 1.5)];
    kept.keep(&rows(&["$c"]));
    kept.floor_here();
    assert_eq!(at_rest(&kept), [("$".to_owned(), 0.0)]);
    kept.start_prompt(0, None);
    assert_eq!(at_rest(&kept), alone);
    kept.wipe();
    assert_eq!(at_rest(&kept), alone);
}

// A shell draws its prompt again further up, over what it erased, or
// under what a job said, and the lines between are then no prompt's.
#[test]
fn a_strip_goes_with_its_prompt_and_those_of_what_was_erased_go() {
    let mut kept = Scrollback::new(100);
    kept.start(&[], line("a"), None);
    kept.end(&rows(&["1"]), ENDED);
    for lines_above in 0..3 {
        kept.start_prompt(lines_above, None);
    }
    let under = rows(&["$", "$", "$", "$", "$"]);
    let strips = |of: &Scrollback| {
        let column = of.column(&under, 80).with_strips(RowsTall::ROW);
        let (_, _, strips) = column
            .in_view(column.rest(RowsTall::of_rows(20)), RowsTall::of_rows(20))
            .into_parts();
        let last = strips.last().map(|strip| strip.heads.prompt.block);
        let above: Vec<usize> = strips.iter().map(|strip| strip.above_row).collect();
        (above, last)
    };
    let (above, last) = strips(&kept);
    assert_eq!(above, [1, 2, 3]);
    kept.prompt_is_at(4);
    assert_eq!(strips(&kept), (vec![1, 2, 5], last), "further down");
    kept.prompt_is_at(1);
    assert_eq!(strips(&kept), (vec![1, 2], last), "further up");
    kept.prompt_is_at(0);
    assert_eq!(strips(&kept), (vec![1], last));
}

#[test]
fn a_command_begun_above_its_prompt_has_the_prompt_above_it_and_every_line_once() {
    let mut kept = Scrollback::new(100);
    kept.keep(&rows(&["hi"]));
    kept.start_prompt(3, Some(hidden("/a")));
    kept.start(&rows(&["$a"]), line("a"), None);
    kept.end(&rows(&["1"]), ENDED);
    let texts: Vec<String> = kept
        .blocks()
        .flat_map(|block| {
            block
                .lines()
                .map(|line| line.text().to_owned())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(texts, ["hi", "$a", "1"]);
    let column = kept.column(&[], 80).with_strips(RowsTall::new(1.5));
    let names: Vec<String> = shown(
        &column,
        column.top_of_last(RowsTall::of_rows(100)),
        100,
        1.5,
    )
    .into_iter()
    .map(|(name, _)| name)
    .collect();
    assert_eq!(names, ["hi", "$a", "-", "1"]);
}

#[test]
fn a_top_whose_line_has_gone_is_the_columns_top_with_none_of_it_off() {
    let mut kept = kept(100);
    let top = {
        let column = kept.column(&[], 80).with_strips(RowsTall::new(1.5));
        let first = column.top_of_last(RowsTall::of_rows(100));
        column.moved(first, RowsUp::new(-0.5)).expect("it moves")
    };
    kept.set_budget(1);
    let column = kept.column(&[], 80).with_strips(RowsTall::new(1.5));
    let first = shown(&column, top, 100, 1.5).remove(0);
    assert!(first.1.abs() < 0.001, "{first:?}");
}

fn changes(kept: &Scrollback) -> Vec<Option<usize>> {
    let of = |heads: Headed| heads.prompt.changes.map(|changes| changes.files);
    headed(kept).into_iter().map(of).collect()
}

fn counted(prompt: BlockId, folder: &str, files: Option<usize>) -> ChangesTold {
    ChangesTold {
        prompt,
        folder: hidden(folder),
        changes: files.map(|files| Changed {
            files,
            ..Changed::default()
        }),
    }
}

// Its header says what was changed as the command began: what git says
// after is of what the command did.
#[test]
fn a_prompt_takes_what_git_says_is_changed_while_it_waits_and_none_once_its_command_began() {
    let mut kept = Scrollback::new(100);
    let first = prompt_in(&mut kept, "/a", 0);
    assert_eq!(changes(&kept), [None]);
    assert!(kept.changes_are(counted(first, "/a", Some(3))));
    assert!(!kept.changes_are(counted(first, "/a", Some(3))), "the same");
    assert!(
        kept.changes_are(counted(first, "/a", Some(4))),
        "asked again"
    );
    assert_eq!(
        kept.newest_prompt()
            .expect("a prompt")
            .changes
            .map(|c| c.files),
        Some(4)
    );
    kept.start(&rows(&["$touch x"]), line("touch"), None);
    assert!(!kept.changes_are(counted(first, "/a", Some(5))), "too late");
    kept.end(&[], ENDED);
    assert!(!kept.changes_are(counted(first, "/a", Some(5))));
    let second = prompt_in(&mut kept, "/a", 0);
    assert_eq!(changes(&kept), [Some(4), None], "no guess is made of it");
    assert!(kept.changes_are(counted(second, "/a", Some(5))));
    assert!(
        kept.changes_are(counted(second, "/a", None)),
        "git did not say"
    );
    assert_eq!(changes(&kept), [Some(4), None]);
}

#[test]
fn what_is_changed_is_of_the_folder_and_the_prompt_asked_of_and_no_other() {
    let mut kept = Scrollback::new(100);
    let drawn = prompt_in(&mut kept, "/a", 0);
    assert!(
        !kept.changes_are(counted(drawn, "/b", Some(1))),
        "another folder"
    );
    assert!(kept.changes_are(counted(drawn, "/a", Some(2))));
    assert_eq!(prompt_in(&mut kept, "/a", 0), drawn, "made anew");
    assert_eq!(changes(&kept), [Some(2)], "drawn again, it keeps its own");
    let command = {
        kept.start(&[], line("a"), None);
        kept.running().expect("it runs").block
    };
    assert!(
        !kept.changes_are(counted(command, "/a", Some(9))),
        "no prompt's"
    );
    kept.end(&rows(&["1"]), ENDED);
    kept.wipe();
    assert!(
        !kept.changes_are(counted(drawn, "/a", Some(9))),
        "it has gone"
    );
}
