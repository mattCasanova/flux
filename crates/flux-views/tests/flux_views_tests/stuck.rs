// The header that stays at a pane's top, over its rows.

use flux_blocks::Scrollback;
use flux_cells::Row;
use flux_color::Color;
use flux_drawlist::{DrawList, Item};
use flux_font::Weight;
use flux_math::{GridSize, Padding, Rect, RowsTall, RowsUp};
use flux_paneframe::{CommandLine, End, PaneFrame};
use flux_testscene::{CELL, Given, given};
use flux_views::{MainArea, View as _};

use crate::helpers::AsContext as _;

const BOUNDS: Rect = Rect::new(230.0, 34.0, 1014.0, 614.0);
// A row and a half: 24 points of the made-up cell's 16 a row.
const STRIP: f32 = 24.0;
const FAILED: End = End::Known {
    exit_code: 2,
    ran_for: None,
};

fn rows(texts: &[&str]) -> Vec<Row> {
    texts.iter().map(|text| Row::from(*text)).collect()
}

// `make`, which printed two rows and may have ended, and then `ls`: the
// view's top so far down, where `make`'s strip is at none, its line at a
// row and a half, and the next strip at four and a half.
fn frame(down: f32, ended: Option<End>) -> PaneFrame {
    let tall = RowsTall::new(STRIP / CELL.height);
    let mut kept = Scrollback::new(99);
    kept.start_prompt(0, Some(b"/tmp/a".to_vec().into()));
    kept.start(&rows(&["make"]), CommandLine::NotKnown, None);
    if let Some(end) = ended {
        kept.end(&rows(&["1", "2"]), end);
        kept.start_prompt(0, None);
        kept.start(&rows(&["ls"]), CommandLine::NotKnown, None);
    } else {
        kept.keep(&rows(&["1", "2"]));
    }
    let under = rows(&["3", "4", "5", "6", "7", "8"]);
    let column = kept.column(&under, 80).with_strips(tall);
    let first = column.top_of_last(RowsTall::of_rows(100));
    let top = column.moved(first, RowsUp::new(-down)).unwrap_or(first);
    let view = column.in_view(top, RowsTall::of_rows(5));
    let stuck = view.stuck().cloned();
    let (rows, off, strips) = view.into_parts();
    let size = GridSize {
        columns: 80,
        rows: 5,
    };
    PaneFrame::new(size, rows)
        .with_scrolled_off(off)
        .with_strips(strips, tall)
        .with_stuck(stuck)
}

fn drawn(given: &mut Given, frame: PaneFrame) -> (DrawList, Rect) {
    let places = given.tabs.current_tab().map(|tab| tab.places(BOUNDS));
    let (pane, place) = places.expect("a tab")[0];
    given.frames.insert(pane, frame);
    let mut list = DrawList::new();
    MainArea::new(Padding::NONE).draw(BOUNDS, given.context(None), &mut list);
    (list, place)
}

// The rects drawn over all the pane's width from its left, each from the
// pane's top down.
fn across(list: &DrawList, place: Rect) -> Vec<(f32, f32, Color)> {
    let wide = list.rects().filter(|(rect, _)| {
        (rect.origin.x - place.origin.x).abs() < 0.01
            && (rect.size.width - place.size.width).abs() < 0.01
    });
    wide.map(|(rect, color)| (rect.origin.y - place.origin.y, rect.size.height, color))
        .collect()
}

// The last grid drawn: where it is from the pane's top, how many cells
// its first row has, and whether they are bold.
fn last_grid(list: &DrawList, place: Rect) -> (f32, usize, bool) {
    let mut grids = list.items().iter().filter_map(|item| match item {
        Item::CellGrid(grid) => Some(grid),
        Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
    });
    let grid = grids.next_back().expect("a grid");
    let cells = &grid.rows[0].cells;
    let is_bold = cells.iter().all(|cell| cell.weight == Weight::Bold);
    (grid.origin.y - place.origin.y, cells.len(), is_bold)
}

#[test]
fn a_frame_with_no_header_stuck_draws_none() {
    let mut given = given();
    let (list, place) = drawn(&mut given, frame(0.0, None));
    let ground = given.theme.ui.sticky_bg;
    assert!(
        across(&list, place)
            .iter()
            .all(|(.., color)| *color != ground)
    );
}

#[test]
fn a_stuck_header_is_at_the_panes_top_over_its_rows_with_its_line_under_it_and_a_rule() {
    let mut given = given();
    let (list, place) = drawn(&mut given, frame(3.0, None));
    let theme = &given.theme;
    let over = across(&list, place);
    let from = over
        .iter()
        .position(|(.., color)| *color == theme.ui.sticky_bg)
        .expect("its ground");
    assert_eq!(over[from - 1], (0.0, STRIP + CELL.height, theme.background));
    assert_eq!(over[from], (0.0, STRIP + CELL.height, theme.ui.sticky_bg));
    let rule = (STRIP + CELL.height - 1.0, 1.0, theme.ui.divider);
    assert_eq!(over.last(), Some(&rule));
    let folder = list.texts().last().expect("its folder");
    assert_eq!(folder.content, "/tmp/a");
    assert!(folder.origin.y > place.origin.y && folder.origin.y < place.origin.y + STRIP);
    let (down, cells, is_bold) = last_grid(&list, place);
    assert!((down - STRIP).abs() < 0.01, "{down}");
    assert!(is_bold, "as a line typed is");
    assert_eq!(cells, 4, "make");
}

// Its strip and line are two rows and a half, and the next strip is a
// row and a half from the top.
#[test]
fn one_the_next_header_pushes_off_is_cut_at_the_panes_top_and_has_no_rule() {
    let mut given = given();
    let (list, place) = drawn(&mut given, frame(3.0, Some(FAILED)));
    let theme = &given.theme;
    let over = across(&list, place);
    let ground = (-CELL.height, STRIP + CELL.height, theme.ui.sticky_failed_bg);
    assert!(over.contains(&ground), "one that failed has its own ground");
    assert!(!over.contains(&(STRIP - 1.0, 1.0, theme.ui.divider)));
    let (down, ..) = last_grid(&list, place);
    assert!((down - (STRIP - CELL.height)).abs() < 0.01, "{down}");
    let clips = list.clipped().filter_map(|(item, clip)| match item {
        Item::CellGrid(_) => clip,
        Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
    });
    assert_eq!(clips.last(), Some(place), "shown only inside the pane");
}
