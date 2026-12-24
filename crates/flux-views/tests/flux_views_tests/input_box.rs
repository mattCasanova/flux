use flux_blocks::Scrollback;
use std::time::Instant;

use flux_cells::{Cell, CellKind, Cursor, CursorShape, Row};
use flux_drawlist::{CellGrid, CellText, DrawList, Fill, FillKind, Item};
use flux_history::History;
use flux_input::{Composing, KeyInput, Modifiers, NamedKey, Press};
use flux_math::{GridSize, Padding, Rect, RowPart, RowsTall, Size};
use flux_mux::{PaneId, Tab};
use flux_paneframe::{BoxRoom, BoxStands, BranchTold, Headed, PaneFrame};
use flux_testscene::{CELL, Given, STRIP_HEIGHT, TERMINAL_FONT, given, named, typed};
use flux_views::{
    BoxKey, BoxShown, Context, Frames, Hit, InputBox, MainArea, RowSays, TerminalStyle, View as _,
    input_box_height,
};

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

#[test]
fn each_pane_is_told_how_tall_its_box_is() {
    let given = given();
    let tab = given.tabs.current_tab().expect("a tab");
    let sizes = MainArea::pane_sizes(tab, PANE, CELL);
    let told: Vec<RowsTall> = sizes.iter().map(|size| size.heights.input_box).collect();
    assert_eq!(told, [RowsTall::new(TALL / CELL.height)]);
}

// Made up, and near enough to a terminal's own: every character from Hangul on
// takes two cells.
fn cells_of(text: &str) -> Vec<Cell> {
    let cells = text.chars().flat_map(|character| {
        let cell = Cell::new(character);
        if character < '\u{1100}' {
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
    assert_eq!(input_box.paste(text), !text.is_empty());
    for _ in 0..back {
        let left = input_box.key(
            &named(NamedKey::ArrowLeft),
            Modifiers::default(),
            &History::new(),
        );
        assert_eq!(left, BoxKey::Edited);
    }
    input_box
}

// The one pane's frame, and its box as a shell's keeper has it.
#[derive(Debug)]
struct Kept<'a> {
    frame: &'a PaneFrame,
    input_box: &'a InputBox,
    has_keys: bool,
    is_dim: bool,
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
        })
    }

    fn running_since(&self, _: PaneId) -> Option<Instant> {
        None
    }

    fn row(&self, _: &Tab) -> RowSays {
        RowSays::default()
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
const LINE: Rect = Rect::new(230.0, 170.0, 320.0, 16.0);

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

// As far as its end with a column for the caret there, and from its caret on
// where that is further back.
#[test]
fn a_line_wider_than_its_pane_shows_its_caret_and_no_blank_while_there_is_text() {
    let long: String = ('a'..='z').chain('0'..='9').chain('A'..='Z').collect();
    let from = |start: usize| -> String { long.chars().skip(start).take(40).collect() };
    let fit: String = long.chars().take(39).collect();
    for (back, start, caret) in [
        (0, 23, 39),
        (1, 23, 38),
        (39, 23, 0),
        (40, 22, 0),
        (50, 12, 0),
        (62, 0, 0),
    ] {
        let seen = Seen::with_the_keys(&holding(&long, back));
        let expected = (from(start), Some((caret, caret + 1)));
        assert_eq!(seen.line(), expected, "{back} from its end");
    }
    let fits = Seen::with_the_keys(&holding(&fit, 0));
    assert_eq!(fits.line(), (fit, Some((39, 40))));
}

#[test]
fn a_wide_character_half_out_of_view_leaves_a_blank_and_one_under_the_caret_is_whole() {
    let wide = "\u{6f22}".repeat(30);
    let (shown, caret) = Seen::with_the_keys(&holding(&wide, 0)).line();
    assert_eq!(
        shown,
        [".", &*"\u{6f22}.".repeat(19)]
            .concat()
            .trim_end_matches('.')
    );
    assert_eq!(caret, Some((39, 40)));
    let (_, on_one) = Seen::with_the_keys(&holding(&wide, 1)).line();
    assert_eq!(on_one, Some((37, 39)));
    // At the other end, the twentieth has one column of the forty.
    let at_its_start = holding(&format!("a{wide}"), 31);
    let (cut_at_its_end, _) = Seen::with_the_keys(&at_its_start).line();
    let whole_ones = ["a", &*"\u{6f22}.".repeat(19)].concat();
    assert_eq!(cut_at_its_end, whole_ones.trim_end_matches('.'));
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

fn composing(text: &str, marked: std::ops::Range<usize>) -> Composing {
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
            input_box.key(&let_go, held, &History::new()),
            BoxKey::Nothing,
            "{key:?}"
        );
        assert_eq!(
            input_box.key(&key, held, &History::new()),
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
    let printed = format!("{input_box:?}");
    assert!(
        !printed.contains("secret") && !printed.contains("unsaid"),
        "{printed}"
    );
}
