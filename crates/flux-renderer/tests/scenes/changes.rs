//! Scenes of the changes column: cards open and folded, the selected
//! and the hovered card with their buttons, each note, the three
//! groups, a path and a line too long, a wide character, numbers too
//! long for their columns, the empty state, a narrow column and a
//! very narrow one, a scrolled one, two at once, and one beside a
//! pane under its frames.

use super::changes_views::{
    beside_rows, groups_view, long_view, notes_view, numbers_view, scrolled_view, two_cards,
    with_selected,
};
use super::panes::{grid_in, view, write};
use crate::stage::{Camera, Stage};
use flux_renderer::{ChangesHit, ChangesLook, ChangesView, Renderer};
use flux_types::{CellData, Color, Rect, ResolvedTheme};
use std::fmt::Write as _;

/// `color` with alpha `alpha`.
const fn faint(color: Color, alpha: f32) -> Color {
    Color::new(color.r, color.g, color.b, alpha)
}

/// The look the app gives a column in the default theme: green and
/// red from its palette, their bands faint, with `hover` under the
/// pointer.
pub(super) fn look(hover: ChangesHit) -> ChangesLook {
    let ansi = ResolvedTheme::default().ansi;
    ChangesLook {
        added: ansi[2],
        added_band: faint(ansi[2], 0.16),
        removed: ansi[1],
        removed_band: faint(ansi[1], 0.16),
        changed: ansi[3],
        hunk: ansi[6],
        hover,
    }
}

/// The column as the app places it: the right 45% of the room the
/// panes share.
pub(super) fn column(stage: Stage) -> Rect {
    let (room, _, _) = stage.pane_room();
    let width = (room.width * 0.45).floor();
    Rect::new(room.x + room.width - width, room.y, width, room.height)
}

/// Draw `view` as surface 7's column in the usual place.
fn show(renderer: &mut Renderer, stage: Stage, view: &ChangesView, hover: ChangesHit) {
    renderer.set_surface_changes(7, Some(view), column(stage), look(hover));
}

/// A scene of one column: its name, the view, and what the pointer
/// is over.
type Case = (&'static str, fn() -> ChangesView, ChangesHit);

pub(crate) fn changes_scenes(camera: &mut Camera) {
    let cases: [Case; 11] = [
        ("changes-two-cards", two_cards, ChangesHit::Outside),
        (
            "changes-selected",
            || with_selected(two_cards(), 1),
            ChangesHit::Outside,
        ),
        ("changes-hovered-open", two_cards, ChangesHit::Open(0)),
        ("changes-hovered-copy", two_cards, ChangesHit::CopyPath(1)),
        ("changes-hovered-chevron", two_cards, ChangesHit::Chevron(1)),
        ("changes-hovered-hunk", two_cards, ChangesHit::Hunk(1)),
        ("changes-notes", notes_view, ChangesHit::Line(9, 9)),
        ("changes-groups", groups_view, ChangesHit::Outside),
        ("changes-too-long", long_view, ChangesHit::Header(1)),
        ("changes-scrolled", scrolled_view, ChangesHit::Outside),
        ("changes-numbers", numbers_view, ChangesHit::Outside),
    ];
    for (name, made, hover) in cases {
        camera.shot(name, |renderer, stage| {
            show(renderer, stage, &made(), hover);
        });
    }
    camera.shot("changes-empty", |renderer, stage| {
        let empty = ChangesView {
            title: "Changes".into(),
            note: Some("Nothing has changed since the last commit.".into()),
            ..ChangesView::default()
        };
        show(renderer, stage, &empty, ChangesHit::Outside);
    });
    camera.shot("changes-narrow", |renderer, stage| {
        narrow(renderer, stage, 30.0);
    });
    camera.shot("changes-very-narrow", |renderer, stage| {
        narrow(renderer, stage, 16.0);
    });
    camera.shot("changes-two-surfaces", |renderer, stage| {
        two_surfaces(renderer, stage);
    });
    camera.shot("changes-beside-a-pane", beside_a_pane);
    write_places(camera);
}

/// The two cards, the second selected, in a column `cells` cells wide.
fn narrow(renderer: &mut Renderer, stage: Stage, cells: f32) {
    let cell = renderer.cell_metrics();
    let place = column(stage);
    let rect = Rect::new(place.x, place.y, (cell.width * cells).round(), place.height);
    let view = with_selected(two_cards(), 1);
    renderer.set_surface_changes(7, Some(&view), rect, look(ChangesHit::Outside));
}

/// Two columns, one over the other: the two cards above, the groups
/// below with a card hovered. Says where each is.
fn two_surfaces(renderer: &mut Renderer, stage: Stage) -> (Rect, Rect) {
    let place = column(stage);
    let half = (place.height * 0.5).floor();
    let top = Rect::new(place.x, place.y, place.width, half);
    let low = Rect::new(place.x, place.y + half, place.width, place.height - half);
    renderer.set_surface_changes(3, Some(&two_cards()), top, look(ChangesHit::Outside));
    renderer.set_surface_changes(9, Some(&groups_view()), low, look(ChangesHit::Header(2)));
    (top, low)
}

/// A pane on the left, the column on the right with the focus, and
/// the frames over both: the column is painted over the pane's cells
/// and under the frame's border.
fn beside_a_pane(renderer: &mut Renderer, stage: Stage) {
    let (room, outer, gap) = stage.pane_room();
    let place = column(stage);
    let pane = Rect::new(room.x, room.y, place.x - gap - room.x, room.height);
    let gutter = Rect::new(pane.x + pane.width, room.y, gap, room.height);
    let theme = ResolvedTheme::default();
    let like = CellData {
        fg: theme.foreground,
        bg: theme.background,
        ..CellData::default()
    };
    // The pane's size in points of the window's layout.
    let points = |pixels: f32| pixels * 14.0 / stage.font;
    let mut grid = grid_in(renderer, stage, (points(pane.width), points(pane.height)));
    for (row, text) in beside_rows().into_iter().enumerate() {
        write(&mut grid, (row, 0), text, like);
    }
    renderer.set_pane_grid(1, &grid, view([pane.x, pane.y], false, false));
    let column_view = with_selected(two_cards(), 0);
    renderer.set_surface_changes(2, Some(&column_view), place, look(ChangesHit::Outside));
    renderer.set_pane_frames(&[gutter], Some(place), room, outer);
}

/// What of the two columns of [`two_surfaces`] every point is over,
/// as text beside the pictures (`changes-places@<stage>.txt`), and
/// where each answers after the other is taken down.
fn write_places(camera: &Camera) {
    let stage = camera.stage;
    let mut renderer = camera.renderer(flux_renderer::GlyphStyle::Regular);
    let (top, low) = two_surfaces(&mut renderer, stage);
    let mut out = String::new();
    for (name, rect) in [("top", top), ("low", low)] {
        writeln!(
            out,
            "{name} {rect:?} fits {}",
            renderer.changes_rows_that_fit(rect)
        )
        .unwrap();
    }
    for id in [3, 9] {
        let hits = super::places::swept(stage, |x, y| {
            format!("{:?}", renderer.changes_hit(id, x, y))
        });
        writeln!(out, "surface {id} hits {hits}").unwrap();
    }
    renderer.set_surface_changes(3, None, top, look(ChangesHit::Outside));
    for id in [3, 9] {
        let hits = super::places::swept(stage, |x, y| {
            format!("{:?}", renderer.changes_hit(id, x, y))
        });
        writeln!(out, "surface {id} after 3 is gone hits {hits}").unwrap();
    }
    std::fs::write(
        camera
            .dir
            .join(format!("changes-places@{}.txt", stage.name)),
        out,
    )
    .unwrap();
}
