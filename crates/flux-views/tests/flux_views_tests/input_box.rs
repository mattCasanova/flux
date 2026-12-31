use flux_blocks::Scrollback;
use std::time::Instant;

use flux_cells::{Cell, CellKind, Cursor, CursorShape, Row};
use flux_drawlist::{CellGrid, CellText, DrawList, Fill, FillKind, Item, Part};
use flux_history::History;
use flux_input::{Composing, KeyInput, Modifiers, NamedKey, Press};
use flux_math::{GridSize, Padding, PaneHeights, Rect, RowPart, RowsTall, Size};
use flux_mux::{PaneId, Tab};
use flux_paneframe::{BoxRoom, BoxStands, BranchTold, Headed, PaneFrame};
use flux_testscene::{CELL, Given, STRIP_HEIGHT, TERMINAL_FONT, given, named, typed};
use flux_views::{
    BoxKey, BoxMenu, BoxPaste, BoxShown, Context, Frames, Hit, InputBox, MainArea, RowSays,
    TerminalStyle, View as _, input_box_height,
};

use crate::helpers::AsContext as _;

// 40 columns and 10 rows of the made-up cell.
const PANE: Rect = Rect::new(230.0, 34.0, 320.0, 160.0);
const SIZE: GridSize = GridSize {
    columns: 40,
    rows: 10,
};
// A point, a line's and 8 under that; a cell's 16; and 8 and a line's point.
const TALL: f32 = 35.0;
const LINES: [Rect; 2] = [
    Rect::new(230.0, 160.0, 320.0, 1.0),
    Rect::new(230.0, 193.0, 320.0, 1.0),
];
const MARK: Rect = Rect::new(230.0, 169.0, 16.0, 16.0);
const FOLDER: &[u8] = b"/Users/someone/src";

pub(crate) fn heads() -> Headed {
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
        heads: Some(heads()),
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

// The two change apart, so whoever keeps what it made of a list keeps
// them apart: output as a program writes, the box at a key or a blink.
#[test]
fn a_pane_s_output_and_its_input_box_are_a_part_each_by_the_pane_s_number() {
    let (given, pane) = with_a_box(BoxStands::Open);
    let runs = drawn(given.context(None)).into_runs();
    let parts: Vec<Option<Part>> = runs.iter().map(|run| run.part).collect();
    let number = pane.number();
    assert_eq!(
        parts,
        [
            None,
            Some(Part::Output(number)),
            Some(Part::InputBox(number))
        ]
    );
    let has_a_grid = |part: usize| {
        let mut items = runs[part].items.iter();
        items.any(|item| matches!(item, Item::CellGrid(_)))
    };
    assert!(has_a_grid(1), "the rows are the output's");
    assert!(has_a_grid(2), "and the typed line is the box's");
}

pub(crate) fn grids(list: &DrawList) -> Vec<(&CellGrid, Rect)> {
    list.clipped()
        .filter_map(|(item, clip)| match item {
            Item::CellGrid(grid) => Some((grid, clip.expect("a pane clips"))),
            Item::Rect { .. } | Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } => None,
        })
        .collect()
}

fn words(list: &DrawList) -> Vec<(&str, f32, f32)> {
    list.items()
        .iter()
        .filter_map(|item| match item {
            Item::Text(text) => Some((text.content.as_str(), text.origin.x, text.origin.y)),
            Item::Rect { .. } | Item::Shadow { .. } | Item::CellGrid(_) | Item::Icon { .. } => None,
        })
        .collect()
}

#[test]
fn a_box_is_two_lines_with_room_inside_each_and_the_terminals_cell() {
    assert_eq!(input_box_height(CELL), RowsTall::new(TALL / CELL.height));
    assert_eq!(STRIP_HEIGHT, RowsTall::new(22.0 / CELL.height));
}

// The eighth of the ten rows is in the room above it, but for its foot.
#[test]
fn the_box_is_at_the_panes_foot_and_no_row_is_drawn_over_it() {
    let (given, _) = with_a_box(BoxStands::Open);
    let list = drawn(given.context(None));
    let grids = grids(&list);
    let [(rows, above), (_, mark), (line, inside)] = grids.as_slice() else {
        panic!("{} grids", grids.len());
    };
    assert_eq!(*above, Rect::new(230.0, 34.0, 320.0, 125.0));
    assert_eq!(rows.rows.len(), 8);
    assert_eq!((*mark, *inside), (MARK, LINE));
    assert_eq!((line.origin, line.size), (inside.origin, rows.size));
    assert_eq!(line.rows, []);
}

// The old Flux's lines are of one color, whoever has the keys, and its mark is
// dim but where a key typed now would go. It says no folder and no branch: the
// strip at the window's foot does.
#[test]
fn it_has_a_line_over_it_and_one_under_and_is_dim_where_nobody_types() {
    let colors = |stands: BoxStands, has_keyboard: bool| {
        let (given, pane) = with_a_box(stands);
        let list = drawn(Context {
            has_keyboard: has_keyboard.then_some(pane),
            cursor_is_on: true,
            ..given.context(None)
        });
        let rule = given.theme.ui.input_rule;
        let lines: Vec<Rect> = list
            .rects()
            .filter(|(_, color)| *color == rule)
            .map(|(rect, _)| rect)
            .collect();
        assert_eq!(lines, LINES);
        assert_eq!(words(&list), []);
        let grids = grids(&list);
        let [row] = grids[1].0.rows.as_slice() else {
            panic!("a mark has one row");
        };
        assert_eq!(row.cells.len(), 1);
        assert_eq!(row.cells[0].text, CellText::Char('\u{276f}'));
        row.cells[0].color
    };
    let ui = given().theme.ui;
    let open = colors(BoxStands::Open, true);
    assert_eq!(open.to_rgb(), ui.input_prompt.to_rgb());
    for dim in [
        colors(BoxStands::Dim, true),
        colors(BoxStands::Open, false),
        colors(BoxStands::Dim, false),
    ] {
        assert_eq!(dim.to_rgb(), ui.input_dim.to_rgb());
    }
}

#[test]
fn in_a_pane_too_narrow_for_the_mark_and_text_there_is_text_alone() {
    let (mut given, pane) = with_a_box(BoxStands::Open);
    for (columns, marked) in [(4, true), (3, false), (1, false)] {
        let frame = given.frames.remove(&pane).expect("a frame");
        let size = GridSize { columns, ..SIZE };
        let room = frame.input_box().expect("its room").clone();
        let narrow = PaneFrame::new(size, Vec::new()).with_input_box(room);
        given.frames.insert(pane, narrow);
        let list = drawn(given.context(None));
        let grids = grids(&list);
        assert_eq!(grids.len(), if marked { 3 } else { 2 }, "{columns}");
        let left = grids.last().expect("the text").1.origin.x - PANE.origin.x;
        assert_eq!(left > 0.0, marked, "{columns}");
    }
}

#[test]
fn its_caret_is_as_the_settings_say_with_the_keyboard_and_there_is_none_without_or_while_dim() {
    let caret = |stands, has_keyboard: bool, shape| -> Vec<Fill> {
        let (given, pane) = with_a_box(stands);
        let context = Context {
            has_keyboard: has_keyboard.then_some(pane),
            cursor_is_on: true,
            terminal: TerminalStyle::new(TERMINAL_FONT).with_cursor(shape),
            ..given.context(None)
        };
        let list = drawn(context);
        let grids = grids(&list);
        assert_eq!(grids[0].0.fills, [], "none is among the rows");
        grids[2].0.fills.clone()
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
    assert_eq!(caret(BoxStands::Open, false, block), []);
    assert_eq!(caret(BoxStands::Dim, true, block), []);
}

#[test]
fn its_caret_is_not_drawn_in_the_off_half_of_a_blink() {
    let (given, pane) = with_a_box(BoxStands::Open);
    let context = Context {
        has_keyboard: Some(pane),
        cursor_is_on: false,
        ..given.context(None)
    };
    let list = drawn(context);
    assert_eq!(grids(&list)[2].0.fills, []);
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
    assert_eq!(grids[0].1, Rect::new(230.0, 34.0, 320.0, 137.0));
    assert_eq!(grids[0].0.rows.len(), 9);
    assert_eq!(grids[2].1, Rect::new(246.0, 181.0, 304.0, CELL.height));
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
    assert_eq!(fills, [&[its_place][..], &[], &[]]);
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

#[test]
fn each_pane_is_told_how_tall_its_box_is() {
    let given = given();
    let tab = given.tabs.current_tab().expect("a tab");
    let sizes = MainArea::pane_sizes(tab, PANE, CELL);
    let told: Vec<RowsTall> = sizes.iter().map(|size| size.heights.input_box).collect();
    assert_eq!(told, [RowsTall::new(TALL / CELL.height)]);
}

// Made up, and near enough to a terminal's own: every character from Hangul on
// takes two cells, and an accent that combines none.
pub(crate) fn cells_of(text: &str) -> Vec<Cell> {
    let cells = text.chars().flat_map(|character| {
        let cell = Cell::new(character);
        if character == '\u{301}' {
            Vec::new()
        } else if character < '\u{1100}' {
            vec![cell]
        } else {
            let second = Cell::BLANK.of_kind(CellKind::WideSpacer);
            vec![cell.of_kind(CellKind::Wide), second]
        }
    });
    cells.collect()
}

fn holding(text: &str, back: usize) -> InputBox {
    let mut input_box = InputBox::new(cells_of);
    let did = input_box.paste(text);
    assert_eq!(did == BoxPaste::Edited, !text.is_empty());
    for _ in 0..back {
        let left = input_box.key(
            &named(NamedKey::ArrowLeft),
            Modifiers::default(),
            &History::new(),
            SIZE.columns,
        );
        assert_eq!(left, BoxKey::Edited);
    }
    input_box
}

// The one pane's frame, and its box as a shell's keeper has it.
#[derive(Debug)]
pub(crate) struct Kept<'a> {
    pub(crate) frame: &'a PaneFrame,
    pub(crate) input_box: &'a InputBox,
    pub(crate) has_keys: bool,
    pub(crate) is_dim: bool,
    pub(crate) menu: Option<BoxMenu<'a>>,
}

impl Frames for Kept<'_> {
    fn frame(&self, _: PaneId) -> Option<&PaneFrame> {
        Some(self.frame)
    }

    fn input_box(&self, _: PaneId) -> Option<BoxShown<'_>> {
        Some(BoxShown {
            input_box: self.input_box,
            has_keys: self.has_keys,
            is_dim: self.is_dim,
            painted: &[],
            offered: None,
        })
    }

    fn menu(&self, _: PaneId) -> Option<BoxMenu<'_>> {
        self.menu
    }

    fn running_since(&self, _: PaneId) -> Option<Instant> {
        None
    }

    fn row(&self, _: &Tab) -> RowSays {
        RowSays::default()
    }

    fn foot(&self, _: PaneId) -> flux_views::FootSays {
        flux_views::FootSays::default()
    }

    fn page(&self, _: PaneId) -> Option<flux_views::PageShown<'_>> {
        None
    }
}

struct Seen {
    list: DrawList,
    area: Option<Rect>,
}

impl Seen {
    fn of(input_box: &InputBox, has_keys: bool, is_dim: bool) -> Self {
        let (given, pane) = with_a_box(BoxStands::Open);
        let kept = Kept {
            frame: &given.frames[&pane],
            input_box,
            has_keys,
            is_dim,
            menu: None,
        };
        let context = Context {
            frames: &kept,
            ..given.context(None)
        };
        let sidebar = flux_views::Sidebar::new(flux_views::SidebarForm::Full, 230.0);
        let root = flux_views::Root {
            sidebar: &sidebar,
            main_area: &MainArea::new(Padding::NONE),
            window_buttons_width: 0.0,
            foot_is: flux_views::FootIs::Off,
            zoom: 1.0,
        };
        Self {
            list: drawn(context),
            area: root.caret_area(WINDOW, context),
        }
    }

    fn with_the_keys(input_box: &InputBox) -> Self {
        Self::of(input_box, true, false)
    }

    // With a dot where no character is drawn, and the columns of the caret.
    fn line(&self) -> (String, Option<(u16, u16)>) {
        let grids = grids(&self.list);
        let (line, _) = grids.last().expect("the line");
        let mut text = String::new();
        for cell in line.rows.iter().flat_map(|row| &row.cells) {
            while text.chars().count() < usize::from(cell.column) {
                text.push('.');
            }
            let CellText::Char(character) = cell.text else {
                panic!("{:?} is no character", cell.text);
            };
            text.push(character);
        }
        let caret = line.fills.first().map(|fill| fill.columns.clone());
        (text, caret.map(|columns| (columns.start, columns.end)))
    }

    // The lines under it, each from where across, how wide and how thick.
    fn under(&self) -> Vec<(f32, f32, f32)> {
        self.list
            .rects()
            .filter(|(rect, _)| rect.bottom().to_bits() == LINE.bottom().to_bits())
            .map(|(rect, _)| {
                (
                    rect.origin.x - LINE.origin.x,
                    rect.size.width,
                    rect.size.height,
                )
            })
            .collect()
    }
}

// The main area in it is `PANE`.
const WINDOW: Rect = Rect::new(0.0, 0.0, 550.0, 194.0);
const LINE: Rect = Rect::new(246.0, 169.0, 304.0, 16.0);

#[test]
fn a_line_is_drawn_a_cell_a_column_with_the_caret_on_its_character() {
    for (text, back, shown, caret) in [
        ("ls -l", 0, "ls.-l", (5, 6)),
        ("ls -l", 1, "ls.-l", (4, 5)),
        ("a\u{6f22}b", 0, "a\u{6f22}.b", (4, 5)),
        ("a\u{6f22}b", 1, "a\u{6f22}.b", (3, 4)),
        ("a\u{6f22}b", 2, "a\u{6f22}.b", (1, 3)),
        ("", 0, "", (0, 1)),
    ] {
        let seen = Seen::with_the_keys(&holding(text, back));
        assert_eq!(
            seen.line(),
            (shown.to_owned(), Some(caret)),
            "{text} {back}"
        );
    }
}

#[test]
fn text_is_in_the_colors_the_theme_has_for_it_and_has_no_caret_without_the_keys() {
    let ui = given().theme.ui;
    let input_box = holding("ls", 0);
    for (has_keys, is_dim, color) in [
        (true, false, ui.input_text),
        (false, false, ui.input_text),
        (false, true, ui.input_dim),
    ] {
        let seen = Seen::of(&input_box, has_keys, is_dim);
        let grids = grids(&seen.list);
        let (line, _) = grids.last().expect("the line");
        assert_eq!(line.rows[0].cells[0].color.to_rgb(), color.to_rgb());
        assert_eq!(!line.fills.is_empty(), has_keys);
        assert_eq!(seen.area.is_some(), has_keys);
    }
}

pub(crate) fn composing(text: &str, marked: std::ops::Range<usize>) -> Composing {
    Composing {
        text: text.to_owned(),
        marked: Some(marked),
    }
}

#[test]
fn text_being_composed_is_at_the_caret_with_lines_under_it_and_is_the_caret_area() {
    let mut input_box = holding("abcd", 2);
    let at = |column: f32, wide: f32| {
        Some(Rect::new(
            LINE.origin.x + column * 8.0,
            LINE.origin.y,
            wide * 8.0,
            16.0,
        ))
    };
    assert_eq!(Seen::with_the_keys(&input_box).area, at(2.0, 1.0));
    assert!(input_box.compose(&composing("\u{304b}\u{306a}", 6..6)));
    let seen = Seen::with_the_keys(&input_box);
    assert_eq!(
        seen.line(),
        ("ab\u{304b}.\u{306a}.cd".to_owned(), Some((6, 7)))
    );
    assert_eq!(
        (seen.under(), seen.area),
        (vec![(16.0, 32.0, 1.0)], at(2.0, 4.0))
    );
    assert!(input_box.compose(&composing("\u{304b}\u{306a}", 3..6)));
    let marked = Seen::with_the_keys(&input_box);
    assert_eq!(marked.line().1, None, "the method has none while it marks");
    assert_eq!(marked.under(), [(16.0, 32.0, 1.0), (32.0, 16.0, 2.0)]);
    assert_eq!(input_box.text(), "abcd");
    assert!(input_box.stop_composing());
    assert_eq!(Seen::with_the_keys(&input_box).under(), []);
}

#[test]
fn what_a_key_is_for_is_said_and_a_key_let_go_is_for_nothing() {
    let ctrl = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    let none = Modifiers::default();
    let mut input_box = holding("ab", 1);
    for (key, held, is_for, text) in [
        (typed("d"), ctrl, BoxKey::Edited, "a"),
        (typed("d"), ctrl, BoxKey::Nothing, "a"),
        (typed("l"), ctrl, BoxKey::ToTheShell(0x0c), "a"),
        (named(NamedKey::Enter), none, BoxKey::Submit, "a"),
        (named(NamedKey::Enter), ctrl, BoxKey::Nothing, "a"),
        (named(NamedKey::Escape), none, BoxKey::Nothing, "a"),
        (typed("c"), ctrl, BoxKey::ToTheShell(0x03), ""),
        (typed("d"), ctrl, BoxKey::ToTheShell(0x04), ""),
    ] {
        let let_go = KeyInput {
            press: Press::Released,
            ..key.clone()
        };
        assert_eq!(
            input_box.key(&let_go, held, &History::new(), SIZE.columns),
            BoxKey::Nothing,
            "{key:?}"
        );
        assert_eq!(
            input_box.key(&key, held, &History::new(), SIZE.columns),
            is_for,
            "{key:?}"
        );
        assert_eq!(input_box.text(), text, "{key:?}");
    }
}

#[test]
fn a_box_prints_nothing_of_what_is_in_it() {
    let mut input_box = holding("secret", 0);
    assert!(input_box.compose(&composing("unsaid", 0..0)));
    let _grows = input_box.fit(SIZE, PaneHeights::NONE);
    let printed = format!("{input_box:?}");
    assert!(
        !printed.contains("secret") && !printed.contains("unsaid") && !printed.contains("'s'"),
        "{printed}"
    );
}
