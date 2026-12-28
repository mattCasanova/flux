// The wash under the block a person has picked out.

use flux_blocks::Scrollback;
use flux_cells::Row;
use flux_color::Color;
use flux_drawlist::{DrawList, Item};
use flux_math::{GridSize, Padding, Rect, RowsTall, RowsUp};
use flux_paneframe::{BlockId, CommandLine, End, PaneFrame};
use flux_testscene::{CELL, given};
use flux_views::{MainArea, View as _};

use crate::helpers::AsContext as _;

const BOUNDS: Rect = Rect::new(230.0, 34.0, 1014.0, 614.0);
// A row and a half: 24 points of the made-up cell's 16 a row.
const STRIP: f32 = 24.0;
const ENDED: End = End::Known {
    exit_code: 0,
    ran_for: None,
};

fn rows(texts: &[&str]) -> Vec<Row> {
    texts.iter().map(|text| Row::from(*text)).collect()
}

// `make`, which printed two rows, `ls`, which printed one, and the prompt
// after them, which has one row: with the view's top so far down, and that
// block picked. From the top, in rows: a strip, `make` and its two to four
// and a half; a strip, `ls` and its one to eight; a strip and the prompt's
// row to ten and a half. The blocks' names come with it, oldest first.
fn frame(down: f32, picked: Option<usize>) -> (PaneFrame, [BlockId; 3]) {
    let tall = RowsTall::new(STRIP / CELL.height);
    let mut kept = Scrollback::new(99);
    let prompt = |lines: &mut Scrollback| {
        lines.start_prompt(0, None);
        lines.newest_prompt().expect("a prompt just started").block
    };
    let make = prompt(&mut kept);
    kept.start(&rows(&["make"]), CommandLine::NotKnown, None);
    kept.end(&rows(&["1", "2"]), ENDED);
    let ls = prompt(&mut kept);
    kept.start(&rows(&["ls"]), CommandLine::NotKnown, None);
    kept.end(&rows(&["x"]), ENDED);
    let waits = prompt(&mut kept);
    let blocks = [make, ls, waits];
    let under = rows(&["> "]);
    let column = kept.column(&under, 80).with_strips(tall);
    let first = column.top_of_last(RowsTall::of_rows(100));
    let top = column.moved(first, RowsUp::new(-down)).unwrap_or(first);
    let view = column.in_view(top, RowsTall::of_rows(12));
    let stuck = view.stuck().cloned();
    let (rows, off, strips) = view.into_parts();
    let size = GridSize {
        columns: 80,
        rows: 12,
    };
    let frame = PaneFrame::new(size, rows)
        .with_scrolled_off(off)
        .with_strips(strips, tall)
        .with_stuck(stuck)
        .with_picked(picked.map(|index| blocks[index]));
    (frame, blocks)
}

// The pane drawn with its view's top so far down and that block picked: all
// that is drawn, and where the pane is.
fn drawn(down: f32, picked: Option<usize>) -> (DrawList, Rect, Color) {
    let mut given = given();
    let places = given.tabs.current_tab().map(|tab| tab.places(BOUNDS));
    let (pane, place) = places.expect("a tab")[0];
    given.frames.insert(pane, frame(down, picked).0);
    let mut list = DrawList::new();
    MainArea::new(Padding::NONE).draw(BOUNDS, given.context(None), &mut list);
    (list, place, given.theme.ui.block_selected)
}

// Where the wash is from the pane's top and how tall, and whether it was
// drawn before the first of the pane's rows.
fn wash(down: f32, picked: Option<usize>) -> Option<(f32, f32, bool)> {
    let (list, place, color) = drawn(down, picked);
    let is_it = |item: &Item| matches!(item, Item::Rect { color: its, .. } if *its == color);
    let at = list.items().iter().position(is_it)?;
    let is_a_grid = |item: &Item| matches!(item, Item::CellGrid(_));
    let first_grid = list.items().iter().position(is_a_grid)?;
    let (rect, _) = list.rects().find(|(_, its)| *its == color)?;
    assert_eq!(rect.origin.x, place.origin.x);
    assert_eq!(rect.size.width, place.size.width, "as wide as the pane");
    Some((
        rect.origin.y - place.origin.y,
        rect.size.height,
        at < first_grid,
    ))
}

#[test]
fn a_pane_with_no_block_picked_has_no_wash() {
    assert_eq!(wash(0.0, None), None);
}

#[test]
fn the_block_picked_is_washed_from_its_header_s_top_to_the_next_header_under_its_rows() {
    assert_eq!(wash(0.0, Some(0)), Some((0.0, 4.5 * 16.0, true)));
    assert_eq!(wash(0.0, Some(1)), Some((4.5 * 16.0, 3.5 * 16.0, true)));
}

#[test]
fn the_last_block_is_washed_to_the_foot_of_what_is_written_and_no_further() {
    assert_eq!(wash(0.0, Some(2)), Some((8.0 * 16.0, 2.5 * 16.0, true)));
}

#[test]
fn one_whose_header_has_left_the_top_is_washed_from_the_pane_s_top() {
    // Two rows down: its strip and half of its first row are off the top.
    assert_eq!(wash(2.0, Some(0)), Some((0.0, 2.5 * 16.0, true)));
}

#[test]
fn one_with_no_part_in_view_has_no_wash() {
    // Six and a half rows down, the top is in the second block's rows.
    assert_eq!(wash(6.5, Some(0)), None);
    assert!(wash(6.5, Some(1)).is_some());
}
