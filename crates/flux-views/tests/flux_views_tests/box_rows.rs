// How what is typed in a pane's box stands on its rows: as the terminal's
// column has it once it has run.

use flux_blocks::{join, wrap};
use flux_cells::{Cell, Row};
use flux_drawlist::{CellGrid, CellText, DrawList};
use flux_history::History;
use flux_input::{Modifiers, NamedKey};
use flux_math::{GridSize, Padding, PaneHeights, Rect, RowPart, RowsTall};
use flux_paneframe::{BoxRoom, BoxStands, PaneFrame};
use flux_testscene::{CELL, given, named};
use flux_views::{BoxKey, BoxPaste, Context, InputBox, MainArea, View as _, input_box_height};

use crate::helpers::AsContext as _;
use crate::input_box::{Kept, cells_of, composing, grids, heads};

const SEEDS: u32 = 200;
const WIDTHS: [u16; 7] = [2, 3, 5, 8, 9, 16, 31];

// The columns of a pane that are the mark's, before the text's.
const MARK: u16 = 2;

// A box whose text has so many columns, with room for so many rows at the foot
// of a pane a few rows taller.
struct Seen {
    rows: Vec<String>,
    // Its column and row.
    caret: Option<(u16, u16)>,
    list: DrawList,
    area: Option<Rect>,
    // Where its first row has its top left.
    from: flux_math::Point,
}

// With a dot for each column with no character, up to the last that has one.
fn drawn_rows(grid: &CellGrid, count: usize) -> Vec<String> {
    let mut rows = vec![String::new(); count];
    for row in &grid.rows {
        let text = &mut rows[usize::from(row.row)];
        for cell in &row.cells {
            while text.chars().count() < usize::from(cell.column) {
                text.push('.');
            }
            let CellText::Char(character) = cell.text else {
                panic!("{:?} is no character", cell.text);
            };
            text.push(character);
        }
    }
    rows
}

fn seen(input_box: &InputBox, columns: u16, count: usize) -> Seen {
    let mut given = given();
    let pane = given.tabs.current_tab().expect("a tab").focus();
    let tall = input_box_height(CELL).and(RowsTall::of_rows(count - 1));
    let size = GridSize {
        columns: columns + MARK,
        rows: u16::try_from(count + 4).expect("few rows"),
    };
    let frame = PaneFrame::new(size, Vec::new()).with_input_box(BoxRoom {
        stands: BoxStands::Open,
        tall,
        heads: Some(heads()),
    });
    given.frames.clear();
    let kept = Kept {
        frame: &frame,
        input_box,
        has_keys: true,
        is_dim: false,
        menu: None,
    };
    let context = Context {
        frames: &kept,
        has_keyboard: Some(pane),
        cursor_is_on: true,
        ..given.context(None)
    };
    let wide = f32::from(size.columns) * CELL.width;
    let window = Rect::new(0.0, 0.0, wide, 34.0 + f32::from(size.rows) * CELL.height);
    let main_area = MainArea::new(Padding::NONE);
    let room = Rect::new(0.0, 34.0, wide, window.size.height - 34.0);
    let mut list = DrawList::new();
    main_area.draw(room, context, &mut list);
    let sidebar =
        flux_views::Sidebar::new(flux_views::SidebarForm::Hidden { as_rail: false }, 230.0);
    let whole = flux_views::Root {
        sidebar: &sidebar,
        main_area: &main_area,
        window_buttons_width: 0.0,
        foot_is: flux_views::FootIs::Off,
        zoom: 1.0,
    };
    let area = whole.caret_area(window, context);
    let (rows, clip) = grids(&list).pop().expect("the box's rows");
    let fits = CELL.fit(clip.size).rows;
    assert_eq!(usize::from(fits), count, "the room there is, and no other");
    let caret = rows
        .fills
        .first()
        .map(|fill| (fill.columns.start, fill.row));
    Seen {
        rows: drawn_rows(rows, count),
        caret,
        from: clip.origin,
        area,
        list: list.clone(),
    }
}

pub(crate) fn holding(text: &str) -> InputBox {
    let mut input_box = InputBox::new(cells_of);
    let did = input_box.paste(text);
    assert_eq!(did == BoxPaste::Edited, !text.is_empty());
    input_box
}

fn presses(input_box: &mut InputBox, key: NamedKey, columns: u16) -> BoxKey {
    let none = Modifiers::default();
    input_box.key(&named(key), none, &History::new(), columns + MARK)
}

// The text with a bar where the caret is.
fn marked(input_box: &InputBox) -> String {
    let mut marked = input_box.clone();
    assert!(marked.composed("|"));
    marked.text().to_owned()
}

struct Dice(u32);

impl Dice {
    fn below(&mut self, sides: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 16) % sides
    }

    // Words, wide characters and line ends, some at the very end.
    fn text(&mut self) -> String {
        let count = self.below(50);
        (0..count)
            .map(|_| match self.below(12) {
                0 => '\n',
                1 => ' ',
                2..=4 => '\u{6f22}',
                other => char::from_digit(other, 36).expect("a digit"),
            })
            .collect()
    }
}

fn as_the_column_has_it(text: &str, columns: u16) -> Vec<String> {
    let rows = text.split('\n').flat_map(|line| {
        let written = Row::new(cells_of(line));
        let kept = join(None, &[written]).pop().expect("a row is a line");
        wrap(&kept, columns)
    });
    let shown = |row: &Row| -> String {
        let cells = row.cells().iter().copied().map(Cell::character);
        let drawn: String = cells
            .map(|one| if one == ' ' { '.' } else { one })
            .collect();
        drawn.trim_end_matches('.').to_owned()
    };
    rows.map(|row| shown(&row)).collect()
}

#[test]
fn a_text_is_wrapped_at_every_width_as_the_column_wraps_it() {
    for seed in 0..SEEDS {
        let text = Dice(seed).text();
        let mut input_box = holding(&text);
        // A caret past a full row would have a row of its own.
        for _ in text.chars() {
            presses(&mut input_box, NamedKey::ArrowLeft, 80);
        }
        for columns in WIDTHS {
            let rows = as_the_column_has_it(&text, columns);
            let now = seen(&input_box, columns, rows.len());
            assert_eq!(now.rows, rows, "{text:?} at {columns}");
            assert_eq!(now.caret, Some((0, 0)), "{text:?} at {columns}");
        }
    }
}

// Each place the caret can be, first to last, and the cell it is drawn on.
fn places(text: &str, columns: u16) -> Vec<(InputBox, (u16, u16))> {
    let mut input_box = holding(text);
    let mut places = Vec::new();
    loop {
        let rows = as_the_column_has_it(text, columns).len() + 1;
        let caret = seen(&input_box, columns, rows).caret.expect("a caret");
        places.push((input_box.clone(), caret));
        if presses(&mut input_box, NamedKey::ArrowLeft, columns) == BoxKey::Nothing {
            places.reverse();
            return places;
        }
    }
}

// On its character, and past the last of a line on the cell after it, which
// is the next row's first where that one's is full.
#[test]
fn the_caret_is_on_its_characters_cell_wherever_it_is() {
    for seed in 0..SEEDS / 16 {
        let text = Dice(seed).text();
        for columns in WIDTHS {
            let mut before: Option<(u16, u16)> = None;
            let characters = text.chars().map(Some).chain([None]);
            for (next, (input_box, (column, row))) in characters.zip(places(&text, columns)) {
                let said = format!("{} at {columns}", marked(&input_box));
                assert!(column < columns, "{said}");
                if let Some(on_it) = next.filter(|next| !next.is_whitespace()) {
                    let count = as_the_column_has_it(&text, columns).len() + 1;
                    let rows = seen(&input_box, columns, count).rows;
                    let there = rows[usize::from(row)].chars().nth(column.into());
                    assert_eq!(there, Some(on_it), "{said}");
                } else {
                    let after = before.unwrap_or((0, 0));
                    let is_full = after.0 == columns;
                    let at = if is_full { (0, after.1 + 1) } else { after };
                    assert_eq!((column, row), at, "{said}");
                }
                before = Some(match next {
                    Some('\n') => {
                        // The row made for the caret goes with it.
                        let is_its_own = before.is_some_and(|(past, _)| past == columns);
                        (0, row + 1 - u16::from(is_its_own))
                    }
                    Some('\u{6f22}') => (column + 2, row),
                    _ => (column + 1, row),
                });
            }
        }
    }
}

// From every place, to the last on the next row that is no further along.
#[test]
fn up_and_down_go_to_the_place_nearest_the_carets_column_on_the_next_row() {
    for seed in 0..SEEDS / 16 {
        let text = Dice(seed).text();
        for columns in WIDTHS {
            let all = places(&text, columns);
            for (input_box, (column, row)) in &all {
                for (key, to) in [
                    (NamedKey::ArrowUp, row.checked_sub(1)),
                    (NamedKey::ArrowDown, row.checked_add(1)),
                ] {
                    let mut moved = input_box.clone();
                    let did = presses(&mut moved, key, columns);
                    let count = as_the_column_has_it(&text, columns).len() + 1;
                    let (to_column, to_row) = seen(&moved, columns, count).caret.expect("a caret");
                    let said = format!("{} at {columns}, {key:?}", marked(input_box));
                    if did != BoxKey::Edited {
                        let is_first = *row == 0 && key == NamedKey::ArrowUp;
                        let rows = as_the_column_has_it(&text, columns).len();
                        let is_last = usize::from(*row) + 1 >= rows;
                        assert!(is_first || is_last, "{said}");
                        assert_eq!(marked(&moved), marked(input_box), "{said}");
                        continue;
                    }
                    // A row the caret alone had is gone once it has left.
                    let text_there = marked(input_box);
                    let (before, after) = text_there.split_once('|').expect("a bar");
                    let had_its_own = *column == 0
                        && !before.is_empty()
                        && !before.ends_with('\n')
                        && (after.is_empty() || after.starts_with('\n'));
                    let gone = u16::from(had_its_own && key == NamedKey::ArrowDown);
                    assert_eq!(Some(to_row + gone), to, "{said}");
                    assert!(to_column <= *column, "{said}: {to_column}");
                    let nearer = all.iter().any(|(_, (other, on))| {
                        *on == to_row && *other > to_column && other <= column
                    });
                    assert!(!nearer, "{said}: {to_column}");
                }
            }
        }
    }
}

#[test]
fn up_and_down_keep_their_column_over_shorter_rows_until_another_key() {
    let mut input_box = holding("one two three\n\nab\nfour five six");
    let go = |typed_in: &mut InputBox, key| {
        presses(typed_in, key, 40);
        marked(typed_in)
    };
    let up = NamedKey::ArrowUp;
    assert_eq!(
        go(&mut input_box, up),
        "one two three\n\nab|\nfour five six"
    );
    assert_eq!(
        go(&mut input_box, up),
        "one two three\n|\nab\nfour five six"
    );
    assert_eq!(
        go(&mut input_box, up),
        "one two three|\n\nab\nfour five six"
    );
    let down = NamedKey::ArrowDown;
    for _ in 0..2_u8 {
        go(&mut input_box, down);
    }
    go(&mut input_box, NamedKey::ArrowLeft);
    assert_eq!(
        go(&mut input_box, down),
        "one two three\n\nab\nf|our five six"
    );
}

#[test]
fn a_tab_is_blanks_to_the_next_eighth_column_or_the_rows_end_and_the_caret_goes_over_it_whole() {
    for (text, columns, rows) in [
        ("a\tb", 40, &["a.......b"][..]),
        ("\t\tc", 40, &["................c"]),
        ("1234567\t8", 40, &["1234567.8"]),
        ("12345678\t9", 40, &["12345678........9"]),
        // As zsh has it: the stop is at the edge, or past it.
        ("12345678\t9", 16, &["12345678", "9"]),
        ("12345678\t9", 12, &["12345678", "9"]),
        ("a\t\tb", 8, &["a", "", "b"]),
        ("a\tb\n\tc", 40, &["a.......b", "........c"]),
    ] {
        let now = seen(&holding(text), columns, rows.len());
        assert_eq!(now.rows, rows, "{text:?} at {columns}");
    }
    let mut input_box = holding("a\tb");
    let mut carets = Vec::new();
    for _ in 0..3_u8 {
        presses(&mut input_box, NamedKey::ArrowLeft, 40);
        carets.push(seen(&input_box, 40, 1).caret);
    }
    assert_eq!(carets, [Some((8, 0)), Some((1, 0)), Some((0, 0))]);
}

fn grows(text: &str, columns: u16, rows: u16, over: f32) -> f32 {
    let heights = PaneHeights {
        over: RowPart::new(over),
        input_box: input_box_height(CELL),
        ..PaneHeights::NONE
    };
    let columns = columns + MARK;
    holding(text).fit(GridSize { columns, rows }, heights).get()
}

// Of 19 points and cells of 16: a box of four rows is 5.1875 rows tall.
#[test]
fn a_box_is_a_row_taller_for_each_of_its_rows_up_to_ten_or_half_its_pane() {
    let lines = |count: usize| "x\n".repeat(count - 1);
    for (count, rows, over, more) in [
        (1, 40, 0.0, 0.0),
        (2, 40, 0.0, 1.0),
        (10, 40, 0.0, 9.0),
        (11, 40, 0.0, 9.0),
        (40, 40, 0.0, 9.0),
        (4, 11, 0.0, 3.0),
        (5, 11, 0.0, 3.0),
        (4, 10, 0.0, 2.0),
        (4, 10, 0.75, 3.0),
        (3, 5, 0.0, 0.0),
        (3, 2, 0.0, 0.0),
    ] {
        let now = grows(&lines(count), 40, rows, over);
        assert!(
            (now - more).abs() < 0.01,
            "{count} in {rows} and {over}: {now}"
        );
    }
    let of_90 = "x".repeat(90);
    for (columns, more) in [
        (100, 0.0),
        (90, 1.0),
        (89, 1.0),
        (30, 3.0),
        (29, 3.0),
        (7, 9.0),
    ] {
        let now = grows(&of_90, columns, 40, 0.0);
        assert!((now - more).abs() < 0.01, "{columns}: {now}");
    }
}

const HEIGHTS: PaneHeights = PaneHeights {
    input_box: RowsTall::new(3.375),
    ..PaneHeights::NONE
};

const fn pane(columns: u16) -> GridSize {
    GridSize {
        columns: columns + MARK,
        rows: 40,
    }
}

// As an editor's: a press on it is to move no text under the pointer.
#[test]
fn a_box_of_more_rows_than_it_shows_moves_only_as_far_as_its_caret_leaves_its_view() {
    let lines: Vec<String> = (0..30_u8).map(|line| format!("l{line}")).collect();
    let mut input_box = holding(&lines.join("\n"));
    let _grows = input_box.fit(pane(40), HEIGHTS);
    let (up, down) = (NamedKey::ArrowUp, NamedKey::ArrowDown);
    let (mut top, mut caret): (usize, usize) = (20, 29);
    for (key, times) in [(up, 15_u8), (down, 9), (up, 23), (down, 29), (up, 5)] {
        for _ in 0..times {
            assert_eq!(presses(&mut input_box, key, 40), BoxKey::Edited);
            let _same = input_box.fit(pane(40), HEIGHTS);
            caret = if key == up { caret - 1 } else { caret + 1 };
            top = top.clamp(caret.saturating_sub(9), caret);
            let now = seen(&input_box, 40, 10);
            assert_eq!(now.rows, lines[top..top + 10], "the caret on {caret}");
            let row = now.caret.map(|(_, row)| usize::from(row));
            assert_eq!(row, Some(caret - top));
        }
    }
}

#[test]
fn with_text_gone_from_the_end_no_row_is_blank_while_there_is_text_above_it() {
    let lines: Vec<String> = (0..30_u8).map(|line| format!("l{line}")).collect();
    let mut input_box = holding(&lines.join("\n"));
    let _grows = input_box.fit(pane(40), HEIGHTS);
    while input_box.text().len() > "l0".len() {
        presses(&mut input_box, NamedKey::Backspace, 40);
        let grows = input_box.fit(pane(40), HEIGHTS).whole_rows();
        let all: Vec<&str> = input_box.text().split('\n').collect();
        let shown = seen(&input_box, 40, grows + 1).rows;
        assert_eq!(shown, all[all.len() - shown.len()..]);
        assert_eq!(shown.len(), all.len().min(10));
    }
}

#[test]
fn at_a_new_width_the_text_at_the_top_stays_there_while_the_caret_allows() {
    let words: Vec<String> = (100..400_u16).map(|word| word.to_string()).collect();
    let mut input_box = holding(&words.concat());
    let fits = |its: &mut InputBox, columns| {
        let _ten = its.fit(pane(columns), HEIGHTS);
    };
    fits(&mut input_box, 30);
    for _ in 0..4_u8 {
        presses(&mut input_box, NamedKey::ArrowUp, 30);
    }
    // Thirty rows and the caret's own: twenty are above, once it has left that.
    fits(&mut input_box, 30);
    assert!(seen(&input_box, 30, 10).rows[0].starts_with("300"));
    fits(&mut input_box, 27);
    assert!(seen(&input_box, 27, 10).rows[0].contains("300"));
}

// One is asked how tall it is after each key, as its owner does, and the other
// never: what the one keeps of its last wrap is never seen in place of a new.
#[test]
fn what_a_box_keeps_is_what_a_new_wrap_would_be() {
    let keys = [
        NamedKey::ArrowLeft,
        NamedKey::ArrowUp,
        NamedKey::Backspace,
        NamedKey::Delete,
        NamedKey::Home,
        NamedKey::ArrowDown,
        NamedKey::End,
    ];
    let few = |number: u32| usize::try_from(number).expect("a few");
    for seed in 0..12 {
        let mut dice = Dice(seed);
        let text = dice.text();
        let (mut keeps, mut never) = (holding(&text), holding(&text));
        for step in 0..40_u8 {
            let columns = WIDTHS[few(dice.below(3)) + 3];
            let digit = char::from_digit(dice.below(30), 36).expect("a digit");
            let key = keys.get(few(dice.below(9)));
            let composes = dice.below(8) == 0;
            for input_box in [&mut keeps, &mut never] {
                input_box.stop_composing();
                if let Some(key) = key {
                    presses(input_box, *key, columns);
                } else {
                    input_box.composed(&digit.to_string());
                }
                if composes {
                    input_box.compose(&composing("\u{304b}", 0..3));
                }
            }
            let _grows = keeps.fit(pane(columns), HEIGHTS);
            let [one, other] = [&keeps, &never].map(|input_box| seen(input_box, columns, 60));
            let said = format!("seed {seed}, step {step}, at {columns}");
            assert_eq!((one.rows, one.caret), (other.rows, other.caret), "{said}");
            assert_eq!(one.area, other.area, "{said}");
        }
    }
}

// More than are asked the cells of at once, twice over.
#[test]
fn a_long_text_is_wrapped_to_its_very_end() {
    let text: String = (0..2_500_u32)
        .map(|nth| char::from_digit(nth % 36, 36).expect("a digit"))
        .collect();
    let now = seen(&holding(&text), 40, 63);
    assert_eq!(now.rows.concat(), text);
    assert_eq!((now.rows[61].len(), now.caret), (40, Some((20, 62))));
}

#[test]
fn an_accent_that_combines_takes_no_cell_and_none_from_what_is_after_it() {
    let mut input_box = holding("e\u{301}xy");
    let mut carets = Vec::new();
    loop {
        let now = seen(&input_box, 40, 1);
        assert_eq!(now.rows, ["exy"]);
        carets.push(now.caret.map(|(column, _)| column));
        if presses(&mut input_box, NamedKey::ArrowLeft, 40) == BoxKey::Nothing {
            break;
        }
    }
    assert_eq!(carets, [Some(3), Some(2), Some(1), Some(1), Some(0)]);
    let at_an_edge = seen(&holding("abe\u{301}xy"), 3, 2);
    assert_eq!(at_an_edge.rows, ["abe", "xy"]);
}

#[test]
fn text_being_composed_over_a_rows_end_has_its_lines_on_both_and_is_one_caret_area() {
    let mut input_box = holding("abcdefgh\nz");
    for _ in 0..2_u8 {
        presses(&mut input_box, NamedKey::ArrowLeft, 10);
    }
    // One of two columns fits on the first row.
    assert!(input_box.compose(&composing("\u{304b}\u{306a}\u{304b}", 0..6)));
    let now = seen(&input_box, 10, 3);
    assert_eq!(now.rows, ["abcdefgh\u{304b}", "\u{306a}.\u{304b}", "z"]);
    assert_eq!(now.caret, None);
    let left = now.from;
    let lines: Vec<(f32, f32, f32, f32)> = now
        .list
        .rects()
        .filter(|(rect, _)| rect.size.height <= 2.0 && rect.origin.x >= left.x)
        .map(|(rect, _)| {
            let from = (rect.origin.x - left.x, rect.bottom() - left.y);
            (from.0, from.1, rect.size.width, rect.size.height)
        })
        .collect();
    assert_eq!(
        lines,
        [
            (64.0, 16.0, 16.0, 1.0),
            (64.0, 16.0, 16.0, 2.0),
            (0.0, 32.0, 32.0, 1.0),
            (0.0, 32.0, 16.0, 2.0),
        ]
    );
    assert_eq!(now.area, Some(Rect::new(left.x, left.y, 80.0, 32.0)));
}
