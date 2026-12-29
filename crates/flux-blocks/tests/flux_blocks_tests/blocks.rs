use std::time::Duration;

use flux_blocks::{BlockId, CommandLine, End, Ended, HiddenBytes, Line, Run, Runs, Scrollback};
use flux_cells::Row;
use flux_math::RowsTall;

use crate::helpers::wrapping;

pub(crate) const ENDED: End = End::Known {
    exit_code: 2,
    ran_for: Some(Duration::from_millis(7)),
};

pub(crate) fn rows(texts: &[&str]) -> Vec<Row> {
    texts.iter().map(|text| Row::from(*text)).collect()
}

fn hidden(text: &str) -> HiddenBytes {
    text.as_bytes().to_vec().into()
}

pub(crate) fn start(kept: &mut Scrollback, above: &[&str], line: &str) {
    kept.start(&rows(above), CommandLine::Said(hidden(line)), None);
}

// Each block in a line: the command and `*` while it runs, `!` once it
// has ended and how is known, `?` where that is not; `<` where its
// first lines have gone; and its lines.
pub(crate) fn said(kept: &Scrollback) -> Vec<String> {
    kept.blocks()
        .map(|block| {
            let command = block.command().map_or(String::new(), |command| {
                let CommandLine::Said(line) = command.line() else {
                    panic!("every line here is said");
                };
                let run = match command.run() {
                    Run::Running => '*',
                    Run::Ended(End::Known { .. }) => '!',
                    Run::Ended(End::NotKnown) => '?',
                };
                format!("{}{run}", String::from_utf8_lossy(line.as_bytes()))
            });
            let lost = if block.lost_lines() { "<" } else { "" };
            let lines: Vec<&str> = block.lines().map(Line::text).collect();
            format!("{command}:{lost}{}", lines.join(","))
        })
        .collect()
}

pub(crate) fn ids(kept: &Scrollback) -> Vec<BlockId> {
    kept.blocks().map(|block| block.id()).collect()
}

// `ls` with two lines, a prompt, `cd` with none, a prompt, and `vi`
// that runs with one.
fn three_commands(budget: usize) -> Scrollback {
    let mut kept = Scrollback::new(budget);
    start(&mut kept, &["$ls"], "ls");
    kept.keep(&rows(&["a"]));
    kept.end(&rows(&["b"]), ENDED);
    start(&mut kept, &["$cd"], "cd");
    kept.end(&[], ENDED);
    start(&mut kept, &["$vi"], "vi");
    kept.keep(&rows(&["c"]));
    kept
}

#[test]
fn a_start_and_an_end_cut_the_lines_into_blocks() {
    let kept = three_commands(100);
    assert_eq!(
        said(&kept),
        [":$ls", "ls!:a,b", ":$cd", "cd!:", ":$vi", "vi*:c"]
    );
    let vi = |block| Runs {
        block,
        line: CommandLine::Said(hidden("vi")),
        title: None,
    };
    assert_eq!(kept.running(), ids(&kept).last().copied().map(vi));
    let texts: Vec<&str> = kept.lines().map(Line::text).collect();
    assert_eq!(
        texts,
        ["$ls", "a", "b", "$cd", "$vi", "c"],
        "one list still"
    );
}

#[test]
fn a_block_says_what_ran_where_and_how_it_ended() {
    let mut kept = Scrollback::new(100);
    kept.start(&[], CommandLine::TooLong, Some(hidden("/a")));
    kept.end(&[], ENDED);
    kept.keep(&rows(&["x"]));
    let blocks: Vec<_> = kept.blocks().collect();
    let command = blocks[0].command().expect("a command's");
    assert_eq!(command.line(), &CommandLine::TooLong);
    assert_eq!(command.folder(), Some(&hidden("/a")));
    assert_eq!(command.run(), Run::Ended(ENDED));
    assert_eq!(blocks[1].command(), None);
}

// The command that runs, once it has ended so.
fn will_end(kept: &Scrollback, how: End) -> Option<Ended> {
    let block = kept.running()?.block;
    Some(Ended { block, how })
}

#[test]
fn how_the_last_command_ended_is_known_after_its_block_has_gone_and_while_another_runs() {
    let mut kept = Scrollback::new(100);
    assert_eq!(kept.last_ended(), None);
    kept.end(&[], ENDED);
    assert_eq!(kept.last_ended(), None, "none ran");
    start(&mut kept, &[], "ls");
    let ls = will_end(&kept, ENDED);
    kept.end(&rows(&["a"]), ENDED);
    start(&mut kept, &["$vi"], "vi");
    kept.set_budget(0);
    assert_eq!(said(&kept), ["vi*:"]);
    assert_eq!(kept.last_ended(), ls);
    let vi = will_end(&kept, End::NotKnown);
    start(&mut kept, &[], "w");
    assert_eq!(kept.last_ended(), vi, "its end was missed");
    let w = will_end(&kept, ENDED);
    kept.end(&[], ENDED);
    kept.wipe();
    assert_eq!((said(&kept), kept.last_ended()), (vec![], w));
}

#[test]
fn a_title_is_the_running_commands_and_goes_with_it() {
    let mut kept = Scrollback::new(100);
    let title = |of: &Scrollback| of.running().and_then(|runs| runs.title);
    kept.title_is(Some(hidden("before")));
    start(&mut kept, &[], "vi");
    assert_eq!(title(&kept), None);
    kept.title_is(Some(hidden("notes.md")));
    kept.keep(&rows(&["a"]));
    assert_eq!(title(&kept), Some(hidden("notes.md")));
    kept.end(&[], ENDED);
    kept.title_is(Some(hidden("after")));
    start(&mut kept, &[], "w");
    assert_eq!(title(&kept), None);
    kept.title_is(Some(hidden("w")));
    start(&mut kept, &[], "x");
    assert_eq!(title(&kept), None, "the end before it was missed");
}

#[test]
fn the_last_that_failed_stands_while_others_end_well_or_are_missed_and_its_block_goes() {
    let mut kept = Scrollback::new(0);
    let mut ran = |how| {
        start(&mut kept, &[], "x");
        let block = kept.running().map(|runs| runs.block);
        kept.end(&[], how);
        assert_eq!(kept.last_ended().map(|ended| ended.block), block);
        (block, kept.last_failed())
    };
    let ended_well = End::Known {
        exit_code: 0_i32,
        ran_for: None,
    };
    assert_eq!(ran(ended_well).1, None);
    let (failed, last_failed) = ran(ENDED);
    assert_eq!(last_failed, failed);
    assert_eq!(ran(ended_well).1, failed);
    assert_eq!(ran(End::NotKnown).1, failed);
    let (again, then_failed) = ran(ENDED);
    assert_eq!(then_failed, again);
    assert_ne!(again, failed);
    kept.wipe();
    assert_eq!((said(&kept), kept.last_failed()), (vec![], again));
}

fn newest(kept: &Scrollback) -> Option<BlockId> {
    kept.newest_prompt().map(|prompt| prompt.block)
}

#[test]
fn the_newest_prompt_is_the_last_that_is_there_whatever_came_after_it() {
    let mut kept = Scrollback::new(100);
    assert_eq!(newest(&kept), None);
    kept.start_prompt(0, None);
    let first = newest(&kept);
    assert_eq!(first, ids(&kept).last().copied());
    start(&mut kept, &["$ls"], "ls");
    kept.end(&rows(&["a"]), ENDED);
    kept.keep(&rows(&["a job's notice"]));
    assert_eq!(newest(&kept), first);
    kept.start_prompt(3, None);
    assert!(newest(&kept) > first);
    kept.prompt_is_at(0);
    assert!(newest(&kept) > first, "drawn again further up");
    kept.wipe();
    let on_the_screen = newest(&kept);
    assert!(on_the_screen > first);
    kept.keep(&rows(&["$ls", "b"]));
    kept.wipe();
    assert_eq!(newest(&kept), None, "it went with its lines");
}

#[test]
fn a_mark_that_was_missed_loses_no_row() {
    let mut no_start = Scrollback::new(100);
    no_start.end(&rows(&["a"]), ENDED);
    no_start.keep(&rows(&["b"]));
    assert_eq!(said(&no_start), [":a,b"], "an end with no start");
    let mut no_end = Scrollback::new(100);
    start(&mut no_end, &[], "one");
    start(&mut no_end, &["a"], "two");
    assert_eq!(said(&no_end), ["one?:a", "two*:"], "a start with no end");
}

// The rest of such a line was on the cursor's row, or erased: the
// screen has no row to say that it ended.
#[test]
fn a_mark_ends_the_line_left_open_also_when_no_row_comes_with_it() {
    let mut started = Scrollback::new(100);
    started.keep(&[wrapping("ab")]);
    start(&mut started, &[], "ls");
    started.keep(&rows(&["c"]));
    assert_eq!(said(&started), [":ab", "ls*:c"]);
    started.keep(&[wrapping("de")]);
    started.end(&[], ENDED);
    started.keep(&rows(&["f"]));
    assert_eq!(said(&started), [":ab", "ls!:c,de", ":f"]);
    assert!(started.lines().all(|line| !line.is_open()));
}

#[test]
fn past_the_budget_the_oldest_lines_go_and_a_block_with_its_last() {
    for (budget, blocks) in [
        (6, &[":$ls", "ls!:a,b", ":$cd", "cd!:", ":$vi", "vi*:c"][..]),
        (5, &["ls!:a,b", ":$cd", "cd!:", ":$vi", "vi*:c"]),
        (4, &["ls!:<b", ":$cd", "cd!:", ":$vi", "vi*:c"]),
        (3, &[":$cd", "cd!:", ":$vi", "vi*:c"]),
        // One that printed nothing goes with the line after it.
        (2, &["cd!:", ":$vi", "vi*:c"]),
        (1, &["vi*:c"]),
        (0, &["vi*:<"]),
    ] {
        assert_eq!(said(&three_commands(budget)), blocks, "{budget}");
    }
}

#[test]
fn a_budget_of_none_holds_only_the_command_that_runs() {
    let mut kept = three_commands(0);
    kept.end(&rows(&["d"]), ENDED);
    kept.keep(&rows(&["e", "f"]));
    assert_eq!(said(&kept), [""; 0]);
}

#[test]
fn a_new_budget_holds_as_many_from_then_on_and_a_smaller_one_lets_the_oldest_go() {
    let mut kept = Scrollback::new(1);
    kept.set_budget(3);
    kept.keep(&rows(&["a", "b", "c", "d"]));
    assert_eq!(said(&kept), [":<b,c,d"]);
    kept.set_budget(2);
    assert_eq!(said(&kept), [":<c,d"]);
}

#[test]
fn a_wipe_leaves_the_block_of_the_command_that_runs_and_no_id_comes_again() {
    let mut kept = three_commands(100);
    let before = ids(&kept);
    kept.wipe();
    assert_eq!(said(&kept), ["vi*:<"]);
    assert_eq!(ids(&kept), before[5..]);
    kept.end(&rows(&["d"]), ENDED);
    kept.wipe();
    assert_eq!(said(&kept), [""; 0]);
    kept.keep(&rows(&["e"]));
    assert_eq!(said(&kept), [":e"]);
    assert!(!before.contains(&ids(&kept)[0]));
}

#[test]
fn a_wipe_above_a_place_keeps_its_line_whole_and_all_under_it() {
    let mut kept = three_commands(100);
    let place = kept.column(&[], 80).top_of_last(RowsTall::of_rows(4));
    kept.wipe_above(place.place());
    assert_eq!(said(&kept), ["ls!:<b", ":$cd", "cd!:", ":$vi", "vi*:c"]);
    let under = rows(&["on the screen"]);
    let on_the_screen = kept.column(&under, 80).top_of_last(RowsTall::of_rows(1));
    kept.wipe_above(on_the_screen.place());
    assert_eq!(said(&kept), ["vi*:<"]);
}

// A place is by the line's number, and a block has no part in it.
#[test]
fn a_place_names_its_line_whatever_blocks_come_and_go_round_it() {
    let mut kept = three_commands(6);
    let place = kept.column(&[], 80).top_of_last(RowsTall::of_rows(2));
    let line = |from: &Scrollback| {
        from.column(&[], 80)
            .in_view(place, RowsTall::of_rows(1))
            .into_parts()
            .0
    };
    assert_eq!(line(&kept), rows(&["$vi"]));
    kept.end(&rows(&["d"]), ENDED);
    start(&mut kept, &["$w"], "w");
    kept.keep(&rows(&["e", "f"]));
    let blocks = ["cd!:", ":$vi", "vi!:c,d", ":$w", "w*:e,f"];
    assert_eq!(said(&kept), blocks);
    assert_eq!(line(&kept), rows(&["$vi"]));
}

#[test]
fn no_debug_text_holds_a_line_a_command_or_a_folder() {
    let mut kept = Scrollback::new(100);
    let line = CommandLine::Said(hidden("SECRET"));
    kept.start(&rows(&["SECRET"]), line, Some(hidden("/SECRET")));
    let blocks: Vec<_> = kept.blocks().collect();
    let text = format!("{kept:?} {blocks:?}");
    assert!(!text.contains("SECRET"), "{text}");
    assert!(text.contains("hidden, 6 bytes"), "{text}");
}
