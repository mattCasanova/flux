use super::*;
use crate::atlas::GlyphStyle;
use crate::ui::changes::ColumnRow;
use flux_types::{Color, ResolvedTheme};

const RECT: Rect = Rect::new(100.0, 50.0, 300.0, 200.0);

fn look(hover: ChangesHit) -> ChangesLook {
    let color = Color::new(0.5, 0.5, 0.5, 1.0);
    ChangesLook {
        added: color,
        added_band: color,
        removed: color,
        removed_band: color,
        changed: color,
        hunk: color,
        hover,
    }
}

fn screen() -> Screen {
    Screen {
        ui: ResolvedTheme::default().ui,
        scale: 1.0,
        ground: Color::new(0.0, 0.0, 0.0, 1.0),
        style: GlyphStyle::Regular,
        cell: (10.0, 20.0),
        ui_family: None,
    }
}

fn view() -> ChangesView {
    ChangesView {
        title: "Changes".into(),
        rows: vec![ColumnRow::Gap],
        ..ChangesView::default()
    }
}

fn drawn(hits: Vec<(Rect, ChangesHit)>) -> Drawn {
    let (view, screen) = (view(), screen());
    Drawn::new(Vec::new(), hits, RECT, asked(&view, &screen).owned())
}

#[test]
fn a_point_is_over_the_last_place_drawn_that_holds_it() {
    let row = Rect::new(110.0, 60.0, 280.0, 20.0);
    let button = Rect::new(300.0, 60.0, 20.0, 20.0);
    let column = drawn(vec![
        (row, ChangesHit::Header(4)),
        (button, ChangesHit::Open(4)),
    ]);
    assert_eq!(column.hit(300.0, 60.0), ChangesHit::Open(4));
    assert_eq!(column.hit(319.5, 79.5), ChangesHit::Open(4));
    assert_eq!(
        column.hit(320.0, 70.0),
        ChangesHit::Header(4),
        "its right edge"
    );
    assert_eq!(column.hit(299.5, 70.0), ChangesHit::Header(4));
    assert_eq!(
        column.hit(200.0, 80.0),
        ChangesHit::Column,
        "the row's foot"
    );
    assert_eq!(column.hit(105.0, 70.0), ChangesHit::Column, "the pad");
}

#[test]
fn nothing_outside_the_rect_is_on_the_column() {
    // A place that reaches past the rect is cut at its edge.
    let column = drawn(vec![(
        Rect::new(0.0, 0.0, 1000.0, 1000.0),
        ChangesHit::Line(1, 2),
    )]);
    assert_eq!(column.hit(100.0, 50.0), ChangesHit::Line(1, 2));
    assert_eq!(column.hit(99.5, 60.0), ChangesHit::Outside);
    assert_eq!(column.hit(400.0, 60.0), ChangesHit::Outside);
    assert_eq!(column.hit(200.0, 250.0), ChangesHit::Outside);
    assert_eq!(column.hit(200.0, 49.5), ChangesHit::Outside);
}

#[test]
fn a_hit_names_its_card() {
    assert_eq!(card_of(ChangesHit::Line(3, 9)), Some(3));
    assert_eq!(card_of(ChangesHit::CopyPath(2)), Some(2));
    assert_eq!(card_of(ChangesHit::Chevron(1)), Some(1));
    assert_eq!(card_of(ChangesHit::Open(5)), Some(5));
    assert_eq!(card_of(ChangesHit::Header(0)), Some(0));
    assert_eq!(card_of(ChangesHit::Hunk(6)), Some(6));
    assert_eq!(card_of(ChangesHit::Fold(7)), Some(7));
    assert_eq!(card_of(ChangesHit::More(8)), Some(8));
    assert_eq!(card_of(ChangesHit::Column), None);
    assert_eq!(card_of(ChangesHit::Outside), None);
}

/// A surface's rect with no room is said once: when it comes to have
/// none, and again only after it has had room. Each surface on its
/// own, and a surface forgotten starts again.
#[test]
fn a_rect_with_no_room_is_said_once_until_it_has_room() {
    let mut columns = Columns::default();
    let said = |columns: &mut Columns, id, room| columns.lost_room(id, room);
    assert!(said(&mut columns, 1, false), "the first rect with no room");
    assert!(!said(&mut columns, 1, false), "not at the next frame");
    assert!(said(&mut columns, 2, false), "another surface's own");
    assert!(!said(&mut columns, 1, true), "room is not said");
    assert!(said(&mut columns, 1, false), "once more after room");
    columns.forget(2);
    assert!(said(&mut columns, 2, false), "a surface forgotten");
    columns.clear();
    assert!(said(&mut columns, 1, false), "every surface forgotten");
}

/// What is asked of the column in `RECT`: `view` on `screen`, with
/// the pointer on nothing.
fn asked<'a>(view: &'a ChangesView, screen: &'a Screen) -> Asked<'a> {
    Asked {
        view,
        rect: RECT,
        look: look(ChangesHit::Outside),
        screen,
    }
}

/// A column is of what it was drawn from, and of nothing that differs
/// from that in its view, its rect, its look or its screen.
#[test]
fn a_column_is_of_what_it_was_drawn_from() {
    let column = drawn(Vec::new());
    let (view, screen) = (view(), screen());
    assert!(column.is_of(&asked(&view, &screen)), "the same");
    let scrolled = ChangesView {
        scroll_row: 1,
        ..view.clone()
    };
    let other_font = Screen {
        ui_family: Some("Helvetica".into()),
        ..screen.clone()
    };
    let scaled = Screen {
        scale: 2.0,
        ..screen.clone()
    };
    let narrower = Rect {
        width: 301.0,
        ..RECT
    };
    let others = [
        ("view", asked(&scrolled, &screen)),
        (
            "rect",
            Asked {
                rect: narrower,
                ..asked(&view, &screen)
            },
        ),
        (
            "look",
            Asked {
                look: look(ChangesHit::Header(0)),
                ..asked(&view, &screen)
            },
        ),
        ("font", asked(&view, &other_font)),
        ("scale", asked(&view, &scaled)),
    ];
    for (what, other) in others {
        assert!(!column.is_of(&other), "another {what}");
    }
}

/// Once every glyph has gone stale, a column is of nothing: the next
/// set draws it again.
#[test]
fn a_column_whose_glyphs_went_stale_is_of_nothing() {
    let mut columns = Columns::default();
    columns.insert(4, drawn(Vec::new()));
    let (view, screen) = (view(), screen());
    let same = asked(&view, &screen);
    assert!(columns.get(4).is_some_and(|column| column.is_of(&same)));
    columns.forget_glyphs();
    assert!(columns.get(4).is_some_and(|column| !column.is_of(&same)));
}
