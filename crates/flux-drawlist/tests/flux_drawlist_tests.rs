// Clippy counts only what is under `#[cfg(test)]` as test code:
// without it, it refuses these tests and the panics they use.
#![cfg(test)]

use flux_color::Color;
use flux_drawlist::{
    Cell, CellGrid, CellRow, CellText, DrawList, Fill, FillKind, Icon, Item, Outline, Text,
};
use flux_font::{Font, Slant, Weight};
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
