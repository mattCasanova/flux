// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_color::Color;
use flux_drawlist::{
    Cell, CellGrid, CellRow, CellText, DrawList, Fill, FillKind, Icon, Item, Outline, Part, Shadow,
    Text,
};
use flux_font::{Face, Font, Slant, Weight};
use flux_math::{Point, Rect};

const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);
const BLUE: Color = Color::new(0.0, 0.0, 1.0, 1.0);

fn label(content: &str) -> Text {
    Text {
        content: content.to_owned(),
        origin: Point::new(4.0, 8.0),
        font: Font::ui(13.0, Weight::Regular),
        color: Color::WHITE,
    }
}

#[test]
fn rects_and_text_keep_the_order_they_were_added_in() {
    let mut list = DrawList::new();
    let back = Rect::new(0.0, 0.0, 100.0, 100.0);
    let front = Rect::new(10.0, 10.0, 20.0, 20.0);
    list.rect(back, Color::WHITE);
    list.text(label("over the back"));
    list.rect(front, RED);
    assert_eq!(
        list.items(),
        [
            Item::Rect {
                rect: back,
                color: Color::WHITE,
                radius: 0.0,
                outline: None,
            },
            Item::Text(label("over the back")),
            Item::Rect {
                rect: front,
                color: RED,
                radius: 0.0,
                outline: None,
            },
        ]
    );
}

#[test]
fn rects_and_texts_read_back_apart() {
    let mut list = DrawList::new();
    let rect = Rect::new(1.0, 2.0, 3.0, 4.0);
    list.rect(rect, Color::WHITE);
    list.text(label("flux"));
    assert_eq!(list.rects().collect::<Vec<_>>(), [(rect, Color::WHITE)]);
    assert_eq!(list.texts().collect::<Vec<_>>(), [&label("flux")]);
}

#[test]
fn rects_with_round_corners_or_an_outline_read_back_with_both() {
    let mut list = DrawList::new();
    let square = Rect::new(0.0, 0.0, 10.0, 10.0);
    let round = Rect::new(20.0, 0.0, 10.0, 10.0);
    let lined = Rect::new(40.0, 0.0, 10.0, 10.0);
    let line = Outline {
        width: 1.0,
        color: RED,
    };
    list.rect(square, Color::WHITE);
    list.rounded(round, 4.0, Color::WHITE);
    list.outlined(lined, 0.0, Color::WHITE, Some(line));
    assert_eq!(
        list.shaped().collect::<Vec<_>>(),
        [(round, 4.0, None), (lined, 0.0, Some(line))]
    );
    assert_eq!(list.rects().count(), 3);
}

fn row(row: u16, letters: &str) -> CellRow {
    CellRow {
        row,
        cells: (0_u16..)
            .zip(letters.chars())
            .map(|(column, letter)| Cell::new(column, letter, Color::WHITE))
            .collect(),
    }
}

fn grid(rows: Vec<CellRow>) -> CellGrid {
    CellGrid {
        origin: Point::new(0.0, 0.0),
        size: 14.0,
        rows,
        fills: Vec::new(),
    }
}

#[test]
fn a_cell_is_regular_and_upright_until_it_says_otherwise() {
    let plain = Cell::new(7, 'x', RED);
    assert_eq!(
        plain,
        Cell {
            column: 7,
            text: CellText::Char('x'),
            color: RED,
            weight: Weight::Regular,
            slant: Slant::Upright,
            within: None,
        }
    );
    assert_eq!(plain.clone().within(2).within, Some(2));
    let bold = plain.clone().bold();
    assert_eq!((bold.weight, bold.slant), (Weight::Bold, Slant::Upright));
    let italic = plain.clone().italic();
    assert_eq!(
        (italic.weight, italic.slant),
        (Weight::Regular, Slant::Italic)
    );
    let both = plain.bold().italic();
    assert_eq!((both.weight, both.slant), (Weight::Bold, Slant::Italic));
    assert_eq!((both.column, both.color), (7, RED));
}

#[test]
fn a_cell_takes_a_character_or_the_code_points_that_draw_as_one() {
    let accented = Cell::new(3, "e\u{301}", RED);
    assert_eq!(accented.text, CellText::Cluster("e\u{301}".into()));
    assert_eq!(Cell::new(3, 'e', RED).text, CellText::Char('e'));
    assert_eq!(
        Cell::new(3, "e", RED).text,
        CellText::Char('e'),
        "one code point is a character, however it was handed over"
    );
}

#[test]
fn a_grid_of_cells_keeps_its_place_among_rects_and_reads_back_apart() {
    let mut list = DrawList::new();
    let behind = Rect::new(0.0, 0.0, 80.0, 17.0);
    let cursor = Rect::new(8.0, 0.0, 8.0, 17.0);
    list.rect(behind, RED);
    list.cell_grid(grid(vec![row(0, "ls")]));
    list.rect(cursor, Color::WHITE);
    assert_eq!(
        list.items(),
        [
            Item::Rect {
                rect: behind,
                color: RED,
                radius: 0.0,
                outline: None,
            },
            Item::CellGrid(grid(vec![row(0, "ls")])),
            Item::Rect {
                rect: cursor,
                color: Color::WHITE,
                radius: 0.0,
                outline: None,
            },
        ]
    );
    assert_eq!(
        list.cell_grids().collect::<Vec<_>>(),
        [&grid(vec![row(0, "ls")])]
    );
    assert_eq!(list.rects().count(), 2);
    assert_eq!(list.texts().count(), 0);
}

#[test]
fn a_grid_holds_only_the_rows_and_the_cells_that_draw_something() {
    let sparse = grid(vec![
        CellRow {
            row: 2,
            cells: vec![
                Cell::new(0, 'a', Color::WHITE),
                Cell::new(79, 'z', Color::WHITE),
            ],
        },
        row(23, "$"),
    ]);
    let rows: Vec<u16> = sparse.rows.iter().map(|row| row.row).collect();
    assert_eq!(rows, [2, 23]);
    let columns: Vec<u16> = sparse.rows[0]
        .cells
        .iter()
        .map(|cell| cell.column)
        .collect();
    assert_eq!(columns, [0, 79]);
}

#[test]
fn a_fill_is_a_color_on_some_columns_of_one_row() {
    let selected = Fill::new(4, 10..20, RED);
    assert_eq!(
        (selected.row, selected.columns.clone(), selected.color),
        (4, 10..20, RED)
    );
    let filled = CellGrid {
        fills: vec![selected.clone()],
        ..grid(vec![row(4, "ls")])
    };
    assert_eq!(filled.fills, [selected]);
}

#[test]
fn a_new_fill_is_the_whole_of_its_cells() {
    assert_eq!(Fill::new(4, 10..20, RED).kind, FillKind::Whole);
}

#[test]
fn a_fill_of_another_kind_keeps_its_row_its_columns_and_its_color() {
    for kind in [
        FillKind::Foot { thickness: 2.0 },
        FillKind::LeftEdge { thickness: 2.0 },
        FillKind::Border { thickness: 1.0 },
    ] {
        let cursor = Fill::new(4, 10..11, RED).of_kind(kind);
        assert_eq!(cursor.kind, kind);
        assert_eq!(
            (cursor.row, cursor.columns.clone(), cursor.color),
            (4, 10..11, RED)
        );
        assert_ne!(cursor, Fill::new(4, 10..11, RED), "{kind:?}");
    }
}

// Which side of the characters a fill is drawn on is asked for, and
// is no fact of its kind.
#[test]
fn a_fill_of_any_kind_is_under_the_text_until_it_is_asked_to_be_over_it() {
    for kind in [
        FillKind::Whole,
        FillKind::Foot { thickness: 2.0 },
        FillKind::LeftEdge { thickness: 2.0 },
        FillKind::Border { thickness: 1.0 },
    ] {
        let under = Fill::new(4, 10..11, RED).of_kind(kind);
        assert!(!under.over_text, "{kind:?}");
        let over = under.clone().over_text();
        assert!(over.over_text, "{kind:?}");
        assert_eq!(
            Fill {
                over_text: false,
                ..over
            },
            under,
            "nothing else of it changes"
        );
    }
}

// A cursor is added after its cell's background, and is over it.
#[test]
fn a_grid_keeps_its_fills_in_the_order_they_were_added() {
    let behind = Fill::new(4, 0..80, RED);
    let cursor = Fill::new(4, 10..11, BLUE).of_kind(FillKind::Foot { thickness: 2.0 });
    let filled = CellGrid {
        fills: vec![behind.clone(), cursor.clone()],
        ..grid(vec![row(4, "ls")])
    };
    assert_eq!(filled.fills, [behind, cursor]);
}

fn clips(list: &DrawList) -> Vec<Option<Rect>> {
    list.clipped().map(|(_, clip)| clip).collect()
}

#[test]
fn with_no_clip_set_nothing_is_clipped() {
    let mut list = DrawList::new();
    list.rect(Rect::new(0.0, 0.0, 10.0, 10.0), RED);
    list.text(label("flux"));
    assert_eq!(clips(&list), [None, None]);
}

#[test]
fn what_is_added_inside_a_clip_shows_inside_it_and_what_is_added_after_does_not() {
    let pane = Rect::new(10.0, 10.0, 100.0, 50.0);
    let mut list = DrawList::new();
    list.rect(Rect::new(0.0, 0.0, 200.0, 200.0), RED);
    list.clip(pane, |inside| {
        inside.rect(Rect::new(0.0, 0.0, 200.0, 200.0), Color::WHITE);
        inside.text(label("flux"));
        inside.icon(Icon::Plus, Rect::new(0.0, 0.0, 16.0, 16.0), RED);
        inside.cell_grid(grid(vec![row(0, "ls")]));
    });
    list.text(label("after"));
    assert_eq!(
        clips(&list),
        [None, Some(pane), Some(pane), Some(pane), Some(pane), None]
    );
    let kinds: Vec<bool> = list
        .clipped()
        .map(|(item, _)| matches!(item, Item::Text(_)))
        .collect();
    assert_eq!(kinds, [false, false, true, false, false, true]);
}

#[test]
fn a_clip_inside_a_clip_is_where_the_two_overlap() {
    let outer = Rect::new(0.0, 0.0, 100.0, 100.0);
    let inner = Rect::new(50.0, 50.0, 100.0, 100.0);
    let both = Rect::new(50.0, 50.0, 50.0, 50.0);
    let mut list = DrawList::new();
    list.clip(outer, |pane| {
        pane.rect(inner, RED);
        pane.clip(inner, |block| {
            block.rect(inner, RED);
        });
        pane.rect(inner, RED);
    });
    assert_eq!(clips(&list), [Some(outer), Some(both), Some(outer)]);
}

#[test]
fn clips_that_share_nothing_leave_a_clip_with_no_size() {
    let mut list = DrawList::new();
    list.clip(Rect::new(0.0, 0.0, 10.0, 10.0), |outer| {
        outer.clip(Rect::new(50.0, 50.0, 10.0, 10.0), |inner| {
            inner.rect(Rect::new(0.0, 0.0, 100.0, 100.0), RED);
        });
    });
    let [Some(clip)] = clips(&list)[..] else {
        panic!("one item, clipped: {:?}", clips(&list));
    };
    assert!(
        clip.size.width == 0.0 && clip.size.height == 0.0,
        "{clip:?}"
    );
}

#[test]
fn a_clip_hands_back_what_its_closure_made() {
    let mut list = DrawList::new();
    let added = list.clip(Rect::new(0.0, 0.0, 10.0, 10.0), |inside| {
        inside.rect(Rect::new(0.0, 0.0, 5.0, 5.0), RED);
        inside.items().len()
    });
    assert_eq!(added, 1);
}

#[test]
fn two_lists_of_the_same_items_differ_when_one_is_clipped() {
    let rect = Rect::new(0.0, 0.0, 5.0, 5.0);
    let mut plain = DrawList::new();
    plain.rect(rect, RED);
    let mut clipped = DrawList::new();
    clipped.clip(Rect::new(0.0, 0.0, 2.0, 2.0), |inside| {
        inside.rect(rect, RED);
    });
    assert_eq!(plain.items(), clipped.items());
    assert_ne!(plain, clipped);
}

fn mono(content: &str) -> Text {
    Text {
        font: Font {
            face: Face::Mono,
            ..Font::ui(14.0, Weight::Regular)
        },
        ..label(content)
    }
}

// A list of one of each, some of it inside a clip.
fn one_of_each() -> DrawList {
    let mut list = DrawList::new();
    let outline = Outline {
        width: 1.0,
        color: BLUE,
    };
    list.outlined(Rect::new(10.0, 20.0, 30.0, 40.0), 4.0, RED, Some(outline));
    list.text(label("Flux's own"));
    list.text(mono("the terminal's"));
    list.clip(Rect::new(0.0, 0.0, 50.0, 60.0), |list| {
        list.icon(Icon::Plus, Rect::new(2.0, 4.0, 16.0, 16.0), BLUE);
        list.cell_grid(CellGrid {
            origin: Point::new(6.0, 8.0),
            fills: vec![Fill::new(0, 0..1, RED).of_kind(FillKind::Foot { thickness: 2.0 })],
            ..grid(vec![row(0, "ab")])
        });
    });
    list
}

#[test]
fn a_list_zoomed_is_as_many_times_as_large_and_a_grid_of_cells_keeps_its_texts_size() {
    let zoomed = one_of_each().zoomed(1.5);
    let outline = Outline {
        width: 1.5,
        color: BLUE,
    };
    assert_eq!(
        zoomed.shaped().collect::<Vec<_>>(),
        [(Rect::new(15.0, 30.0, 45.0, 60.0), 6.0, Some(outline))]
    );
    let texts: Vec<(Point, f32)> = zoomed
        .texts()
        .map(|text| (text.origin, text.font.size))
        .collect();
    assert_eq!(
        texts,
        [(Point::new(6.0, 12.0), 19.5), (Point::new(6.0, 12.0), 21.0)],
        "a line in either face"
    );
    assert_eq!(
        zoomed.icons().collect::<Vec<_>>(),
        [(Icon::Plus, Rect::new(3.0, 6.0, 24.0, 24.0), BLUE)]
    );
    let grids: Vec<&CellGrid> = zoomed.cell_grids().collect();
    let [cells] = grids[..] else {
        panic!("one grid, not {}", grids.len());
    };
    assert_eq!(cells.origin, Point::new(9.0, 12.0));
    assert_eq!(cells.size, 14.0, "a cell is the measurer's");
    assert_eq!(
        cells.fills,
        one_of_each()
            .cell_grids()
            .next()
            .map_or_else(Vec::new, |grid| grid.fills.clone()),
        "and so is a line on it"
    );
    let clip = Some(Rect::new(0.0, 0.0, 75.0, 90.0));
    assert_eq!(clips(&zoomed), [None, None, None, clip, clip]);
}

#[test]
fn a_list_zoomed_by_one_is_the_list() {
    assert_eq!(one_of_each().zoomed(1.0), one_of_each());
}

// A clip that is open when the list is zoomed is zoomed with it. None is,
// as a clip ends with its closure, but nothing here turns on that.
#[test]
fn what_is_added_to_a_zoomed_list_is_not_zoomed_again() {
    let mut list = one_of_each().zoomed(2.0);
    list.rect(Rect::new(1.0, 1.0, 1.0, 1.0), RED);
    assert_eq!(
        list.rects().last(),
        Some((Rect::new(1.0, 1.0, 1.0, 1.0), RED))
    );
}

#[test]
fn a_list_appended_comes_after_and_keeps_its_clips_inside_the_one_open() {
    let inner = Rect::new(0.0, 0.0, 50.0, 60.0);
    let outer = Rect::new(25.0, 0.0, 100.0, 100.0);
    let mut list = DrawList::new();
    list.rect(Rect::new(1.0, 1.0, 1.0, 1.0), BLUE);
    list.append(one_of_each());
    list.clip(outer, |list| list.append(one_of_each()));
    assert_eq!(list.items().len(), 11);
    assert_eq!(list.items()[1..6], *one_of_each().items());
    assert_eq!(list.items()[6..], *one_of_each().items());
    let both = Some(Rect::new(25.0, 0.0, 25.0, 60.0));
    assert_eq!(
        clips(&list),
        [
            None,
            None,
            None,
            None,
            Some(inner),
            Some(inner),
            Some(outer),
            Some(outer),
            Some(outer),
            both,
            both
        ]
    );
}

const SHADE: Shadow = Shadow {
    blur: 8.0,
    right: 1.0,
    down: 4.0,
    color: Color::new(0.0, 0.0, 0.0, 0.5),
};

#[test]
fn a_shadow_is_an_item_of_its_own_and_no_rect() {
    let mut list = DrawList::new();
    let cast = Rect::new(10.0, 10.0, 20.0, 20.0);
    list.shadow(cast, 6.0, SHADE);
    list.rounded(cast, 6.0, RED);
    assert_eq!(list.shadows().collect::<Vec<_>>(), [(cast, 6.0, SHADE)]);
    assert_eq!(list.rects().collect::<Vec<_>>(), [(cast, RED)]);
    assert_eq!(list.shaped().count(), 1);
    assert!(matches!(list.items()[0], Item::Shadow { .. }));
}

#[test]
fn a_shadow_zoomed_spreads_and_falls_as_many_times_as_far() {
    let mut list = DrawList::new();
    list.shadow(Rect::new(10.0, 10.0, 20.0, 20.0), 6.0, SHADE);
    let twice = Shadow {
        blur: 16.0,
        right: 2.0,
        down: 8.0,
        ..SHADE
    };
    assert_eq!(
        list.zoomed(2.0).shadows().collect::<Vec<_>>(),
        [(Rect::new(20.0, 20.0, 40.0, 40.0), 12.0, twice)]
    );
}

// Each run of a list as its part's name and the colors of its rects.
fn runs(list: DrawList) -> Vec<(Option<Part>, Vec<Color>)> {
    let colors = |items: &[Item]| -> Vec<Color> {
        let rects = items.iter().filter_map(|item| match item {
            Item::Rect { color, .. } => Some(*color),
            Item::Shadow { .. } | Item::Text(_) | Item::Icon { .. } | Item::CellGrid(_) => None,
        });
        rects.collect()
    };
    let runs = list.into_runs();
    for run in &runs {
        assert_eq!(run.items.len(), run.clips.len(), "a clip for each item");
    }
    runs.iter()
        .map(|run| (run.part, colors(&run.items)))
        .collect()
}

const SPOT: Rect = Rect::new(0.0, 0.0, 10.0, 10.0);

#[test]
fn a_list_is_its_parts_and_what_lies_between_them_in_order_with_nothing_left_out() {
    let mut list = DrawList::new();
    list.rect(SPOT, Color::WHITE);
    list.part(Part::Output(3), |list| {
        list.rect(SPOT, RED);
        list.rect(SPOT, BLUE);
    });
    list.part(Part::InputBox(3), |list| list.rect(SPOT, RED));
    list.rect(SPOT, BLUE);
    list.part(Part::Sidebar, |list| list.rect(SPOT, Color::WHITE));
    assert_eq!(
        runs(list),
        [
            (None, vec![Color::WHITE]),
            (Some(Part::Output(3)), vec![RED, BLUE]),
            (Some(Part::InputBox(3)), vec![RED]),
            (None, vec![BLUE]),
            (Some(Part::Sidebar), vec![Color::WHITE]),
        ]
    );
    assert_eq!(runs(DrawList::new()), []);
}

#[test]
fn a_part_with_nothing_in_it_is_no_run_and_one_inside_another_is_of_the_outer() {
    let mut list = DrawList::new();
    list.part(Part::Menu, |_| {});
    list.part(Part::Sidebar, |list| {
        list.rect(SPOT, RED);
        list.part(Part::Tooltip, |list| list.rect(SPOT, BLUE));
        list.rect(SPOT, RED);
    });
    assert_eq!(runs(list), [(Some(Part::Sidebar), vec![RED, BLUE, RED])]);
}

#[test]
fn a_part_keeps_the_clip_each_of_its_items_was_added_in() {
    let clip = Rect::new(2.0, 2.0, 4.0, 4.0);
    let mut list = DrawList::new();
    list.part(Part::Foot, |list| {
        list.rect(SPOT, RED);
        list.clip(clip, |list| list.rect(SPOT, BLUE));
    });
    let runs = list.into_runs();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].clips, [None, Some(clip)]);
}

#[test]
fn a_list_appended_brings_its_parts_unless_a_part_is_open_where_it_lands() {
    let title = || {
        let mut own = DrawList::new();
        own.rect(SPOT, Color::WHITE);
        own.part(Part::TitleBar, |own| own.rect(SPOT, RED));
        own
    };
    let mut list = DrawList::new();
    list.rect(SPOT, BLUE);
    list.append(title().zoomed(2.0));
    assert_eq!(
        runs(list),
        [
            (None, vec![BLUE, Color::WHITE]),
            (Some(Part::TitleBar), vec![RED]),
        ]
    );
    let mut inside = DrawList::new();
    inside.part(Part::Over, |over| over.append(title()));
    assert_eq!(runs(inside), [(Some(Part::Over), vec![Color::WHITE, RED])]);
}
