use flux_blocks::Scrollback;
use flux_cells::{Cursor, CursorShape, Row};
use flux_drawlist::{CellGrid, DrawList, Fill, FillKind, Item};
use flux_math::{GridSize, Padding, Rect, RowPart, RowsTall, Size};
use flux_mux::PaneId;
use flux_paneframe::{BoxRoom, BoxStands, BranchTold, Headed, PaneFrame};
use flux_testscene::{CELL, Given, STRIP_HEIGHT, TERMINAL_FONT, given};
use flux_views::{Context, Hit, MainArea, TerminalStyle, View as _, input_box_height};

use crate::helpers::AsContext as _;

// 40 columns and 10 rows of the made-up cell.
const PANE: Rect = Rect::new(230.0, 34.0, 320.0, 160.0);
const SIZE: GridSize = GridSize {
    columns: 40,
    rows: 10,
};
// A header's 22 points, a cell's 16 and 8 under it.
const TALL: f32 = 46.0;
const BOX: Rect = Rect::new(230.0, 148.0, 320.0, TALL);
const FOLDER: &[u8] = b"/Users/someone/src";

fn heads() -> Headed {
    let mut kept = Scrollback::new(9);
    kept.start_prompt(0, Some(FOLDER.to_vec().into()));
    let prompt = kept.newest_prompt().expect("a prompt").block;
    let _changed = kept.branch_is(BranchTold {
        prompt,
        folder: FOLDER.to_vec().into(),
        branch: Some(b"main".to_vec().into()),
    });
    Headed {
        prompt: kept.newest_prompt().expect("a prompt"),
        command: None,
    }
}

fn with_a_box(stands: BoxStands) -> (Given, PaneId) {
    let mut given = given();
    let tab = given.tabs.current_tab().expect("a tab");
    let pane = tab.focus();
    let room = BoxRoom {
        stands,
        tall: input_box_height(CELL),
        heads: heads(),
    };
    let rows = (1..=10_u8).map(|row| Row::from(format!("row {row}").as_str()));
    let frame = PaneFrame::new(SIZE, rows.collect()).with_input_box(room);
    given.frames.insert(pane, frame);
    (given, pane)
}

fn drawn(context: Context<'_>) -> DrawList {
    let mut list = DrawList::new();
    MainArea::new(Padding::NONE).draw(PANE, context, &mut list);
    list
}

fn grids(list: &DrawList) -> Vec<(&CellGrid, Rect)> {
    list.clipped()
        .filter_map(|(item, clip)| match item {
            Item::CellGrid(grid) => Some((grid, clip.expect("a pane clips"))),
            Item::Rect { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
        .collect()
}

fn words(list: &DrawList) -> Vec<(&str, f32, f32)> {
    list.items()
        .iter()
        .filter_map(|item| match item {
            Item::Text(text) => Some((text.content.as_str(), text.origin.x, text.origin.y)),
            Item::Rect { .. } | Item::CellGrid(_) | Item::Icon { .. } => None,
        })
        .collect()
}

#[test]
fn a_box_is_a_header_the_terminals_cell_and_a_little_room() {
    assert_eq!(input_box_height(CELL), RowsTall::new(TALL / CELL.height));
    assert_eq!(STRIP_HEIGHT, RowsTall::new(22.0 / CELL.height));
}

// The seventh and the eighth of the ten rows are in the room above it, the
// eighth but for its foot.
#[test]
fn the_box_is_at_the_panes_foot_and_no_row_is_drawn_over_it() {
    let (given, _) = with_a_box(BoxStands::Open);
    let list = drawn(given.context(None));
    let grids = grids(&list);
    let [(rows, above), (line, inside)] = grids.as_slice() else {
        panic!("{} grids", grids.len());
    };
    assert_eq!(*above, Rect::new(230.0, 34.0, 320.0, 114.0));
    assert_eq!(rows.rows.len(), 8);
    let under_its_header = Rect::new(BOX.origin.x, BOX.origin.y + 22.0, 320.0, CELL.height);
    assert_eq!(*inside, under_its_header);
    assert_eq!((line.origin, line.size), (inside.origin, rows.size));
    assert_eq!(line.rows, []);
}

#[test]
fn its_header_is_a_prompts_with_the_folder_and_the_branch_dim_while_it_is() {
    let colors = |stands: BoxStands| {
        let (given, _) = with_a_box(stands);
        let list = drawn(given.context(None));
        let words = words(&list);
        let named: Vec<&str> = words.iter().map(|(text, ..)| *text).collect();
        assert_eq!(named, ["~/src", "git:(main)"]);
        assert!(words.iter().all(|(_, _, y)| (148.0..170.0).contains(y)));
        assert_eq!(words[0].1.to_bits(), BOX.origin.x.to_bits());
        let colors: Vec<_> = list
            .items()
            .iter()
            .filter_map(|item| match item {
                Item::Text(text) => Some(text.color),
                Item::Rect { .. } | Item::CellGrid(_) | Item::Icon { .. } => None,
            })
            .collect();
        let line = list.items().iter().find_map(|item| match item {
            Item::Rect { rect, color, .. } if rect.origin == BOX.origin => Some(*color),
            _ => None,
        });
        (colors, line.expect("a line across its top"))
    };
    let ui = given().theme.ui;
    let (open, line) = colors(BoxStands::Open);
    assert!(!open.contains(&ui.input_dim) && open[0] != open[1]);
    assert_ne!(line, ui.input_rule);
    assert_eq!(
        colors(BoxStands::Dim),
        (vec![ui.input_dim; 2], ui.input_rule)
    );
}

#[test]
fn its_caret_is_as_the_settings_say_with_the_keyboard_a_border_without_and_none_while_dim() {
    let caret = |stands, has_keyboard: bool, shape| -> Vec<Fill> {
        let (given, pane) = with_a_box(stands);
        let context = Context {
            has_keyboard: has_keyboard.then_some(pane),
            terminal: TerminalStyle::new(TERMINAL_FONT).with_cursor(shape),
            ..given.context(None)
        };
        let list = drawn(context);
        let grids = grids(&list);
        assert_eq!(grids[0].0.fills, [], "none is among the rows");
        grids[1].0.fills.clone()
    };
    let theme = given().theme;
    let at_its_start = |kind| Fill::new(0, 0..1, theme.ui.cursor).of_kind(kind);
    let (block, bar) = (CursorShape::Block, CursorShape::Bar);
    assert_eq!(
        caret(BoxStands::Open, true, block),
        [at_its_start(FillKind::Whole)]
    );
    let line = FillKind::LeftEdge { thickness: 2.0 };
    assert_eq!(
        caret(BoxStands::Open, true, bar),
        [at_its_start(line).over_text()]
    );
    let border = FillKind::Border { thickness: 1.0 };
    assert_eq!(
        caret(BoxStands::Open, false, block),
        [at_its_start(border).over_text()]
    );
    assert_eq!(caret(BoxStands::Dim, true, block), []);
}

// Its foot is the pane's, though that is no whole number of rows down.
#[test]
fn in_a_pane_with_a_part_of_a_row_over_the_box_is_still_at_the_foot() {
    let (mut given, pane) = with_a_box(BoxStands::Open);
    let frame = given.frames.remove(&pane).expect("a frame");
    given
        .frames
        .insert(pane, frame.with_over(RowPart::new(0.75)));
    let mut list = DrawList::new();
    let taller = Rect {
        size: Size::new(PANE.size.width, PANE.size.height + 12.0),
        ..PANE
    };
    MainArea::new(Padding::NONE).draw(taller, given.context(None), &mut list);
    let grids = grids(&list);
    assert_eq!(grids[0].1, Rect::new(230.0, 34.0, 320.0, 126.0));
    assert_eq!(grids[0].0.rows.len(), 8);
    assert_eq!(grids[1].1, Rect::new(230.0, 182.0, 320.0, CELL.height));
    assert!(
        words(&list)
            .iter()
            .all(|(_, _, y)| (160.0..182.0).contains(y))
    );
}

// While a command runs the caret is its own.
#[test]
fn a_programs_cursor_is_drawn_among_the_rows_over_a_dim_box() {
    let (mut given, pane) = with_a_box(BoxStands::Dim);
    let frame = given.frames.remove(&pane).expect("a frame");
    given
        .frames
        .insert(pane, frame.with_cursor(Cursor::at(3, 1)));
    let list = drawn(given.context(None));
    let grids = grids(&list);
    let fills: Vec<&[Fill]> = grids.iter().map(|(grid, _)| &*grid.fills).collect();
    let its_place = Fill::new(1, 3..4, given.theme.ui.cursor);
    assert_eq!(fills, [&[its_place][..], &[]]);
    assert_eq!(grids[0].0.origin, PANE.origin);
}

#[test]
fn a_press_on_the_box_is_its_panes_as_one_on_its_rows_is() {
    let (given, pane) = with_a_box(BoxStands::Open);
    let context = given.context(None);
    let main_area = MainArea::new(Padding::NONE);
    for y in [40.0, 150.0, 175.0, 193.0] {
        let at = flux_math::Point::new(300.0, y);
        assert_eq!(main_area.hit(PANE, context, at), Some(Hit::Pane(pane)));
    }
}

// Until keys go to a box no terminal is told of one, so none is shown.
#[test]
fn no_pane_is_told_of_a_box_yet() {
    let given = given();
    let tab = given.tabs.current_tab().expect("a tab");
    let sizes = MainArea::pane_sizes(tab, PANE, CELL);
    assert!(sizes.iter().all(|size| size.heights.input_box.is_none()));
}
