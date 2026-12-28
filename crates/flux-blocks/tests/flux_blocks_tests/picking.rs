use flux_blocks::{Beside, BlockId, CommandLine, End, Scrollback};
use flux_cells::Row;
use flux_math::RowsTall;

const ENDED: End = End::Known {
    exit_code: 0,
    ran_for: None,
};
const STRIP: RowsTall = RowsTall::new(1.5);

fn rows(texts: &[&str]) -> Vec<Row> {
    texts.iter().map(|text| Row::from(*text)).collect()
}

fn line(text: &str) -> CommandLine {
    CommandLine::Said(text.as_bytes().to_vec().into())
}

fn prompt(kept: &mut Scrollback) -> BlockId {
    kept.start_prompt(0, None);
    kept.newest_prompt().expect("a prompt just started").block
}

fn ran(kept: &mut Scrollback, said: &str, wrote: &[&str]) -> BlockId {
    let block = prompt(kept);
    kept.start(&rows(&["$ typed"]), line(said), None);
    kept.end(&rows(wrote), ENDED);
    block
}

// Three commands that ended, and the prompt that waits under a box.
fn three() -> (Scrollback, [BlockId; 3], BlockId) {
    let mut kept = Scrollback::new(100);
    let blocks = [
        ran(&mut kept, "one", &["1"]),
        ran(&mut kept, "two", &["2", "2"]),
        ran(&mut kept, "three", &["3"]),
    ];
    let waits = prompt(&mut kept);
    (kept, blocks, waits)
}

#[test]
fn a_step_from_none_picked_is_to_the_newest_block_and_never_to_the_prompt_that_waits() {
    let (kept, [_, _, newest], waits) = three();
    let column = kept.column(&[], 80).with_strips(STRIP).but_for(Some(waits));
    for way in [Beside::Above, Beside::Below] {
        assert_eq!(column.block_beside(None, way), Some(newest));
    }
    assert_eq!(column.block_beside(Some(newest), Beside::Below), None);
    assert_eq!(column.top_of(waits), None, "the box heads that one");
}

#[test]
fn a_step_goes_to_the_block_above_or_below_and_stops_at_either_end() {
    let (kept, [oldest, middle, newest], waits) = three();
    let column = kept.column(&[], 80).with_strips(STRIP).but_for(Some(waits));
    assert_eq!(
        column.block_beside(Some(newest), Beside::Above),
        Some(middle)
    );
    assert_eq!(
        column.block_beside(Some(middle), Beside::Above),
        Some(oldest)
    );
    assert_eq!(column.block_beside(Some(oldest), Beside::Above), None);
    assert_eq!(
        column.block_beside(Some(oldest), Beside::Below),
        Some(middle)
    );
    assert_eq!(
        column.block_beside(Some(middle), Beside::Below),
        Some(newest)
    );
}

#[test]
fn a_prompt_with_no_box_over_it_is_a_block_to_step_to() {
    let (kept, [_, _, newest], waits) = three();
    let column = kept.column(&[], 80).with_strips(STRIP);
    assert_eq!(column.block_beside(None, Beside::Above), Some(waits));
    assert_eq!(
        column.block_beside(Some(waits), Beside::Above),
        Some(newest)
    );
}

#[test]
fn a_step_from_a_block_that_has_gone_is_to_the_newest() {
    let (mut kept, [oldest, _, _], _) = three();
    kept.wipe();
    let again = ran(&mut kept, "four", &["4"]);
    let waits = prompt(&mut kept);
    let column = kept.column(&[], 80).with_strips(STRIP).but_for(Some(waits));
    assert_eq!(column.top_of(oldest), None);
    assert_eq!(
        column.block_beside(Some(oldest), Beside::Above),
        Some(again)
    );
}

#[test]
fn a_column_with_no_strips_has_no_block_to_pick() {
    let (kept, [oldest, _, _], _) = three();
    let column = kept.column(&[], 80);
    assert_eq!(column.block_beside(None, Beside::Above), None);
    assert_eq!(column.top_of(oldest), None);
    assert_eq!(column.last_ended(), None);
}

#[test]
fn a_view_with_its_top_on_a_block_starts_at_its_strip() {
    let (kept, [oldest, middle, _], waits) = three();
    let column = kept.column(&[], 80).with_strips(STRIP).but_for(Some(waits));
    let room = RowsTall::new(4.0);
    let top = column.top_of(middle).expect("it is there");
    let (_, _, strips) = column.in_view(top, room).into_parts();
    let first = strips.first().expect("its strip is in view");
    assert_eq!(first.heads.prompt.block, middle);
    assert_eq!(first.top.get(), 0.0);
    let above = column.top_of(oldest).expect("it is there");
    assert!(column.is_above(above, top));
}

#[test]
fn the_newest_block_whose_command_has_ended_is_not_one_that_runs_or_a_bare_prompt() {
    let (mut kept, [_, _, newest], _) = three();
    let last_ended = |lines: &Scrollback| lines.column(&[], 80).with_strips(STRIP).last_ended();
    assert_eq!(last_ended(&kept), Some(newest));
    kept.start(&rows(&["$ sleep 9"]), line("sleep 9"), None);
    assert_eq!(last_ended(&kept), Some(newest), "the one that runs has not");
    kept.end(&rows(&[]), ENDED);
    assert_ne!(last_ended(&kept), Some(newest));
    assert!(last_ended(&kept).is_some());
}
