//! The changes column's places: what each answers when pressed,
//! where its rows stop, and that each surface keeps its own column.
//! Every place is found by asking the column, a pixel at a time, what
//! is there: what was drawn, not what was asked for.

use super::pixels::{HEIGHT, WIDTH, has_ink, renderer};
use flux_renderer::{
    ChangeMark, ChangesHit, ChangesLook, ChangesView, ColumnRow, LineKind, Renderer,
};
use flux_types::{Color, Rect, ResolvedTheme, num};

/// Where a column is drawn: the right half of the window, its foot
/// well short of the window's, so a row drawn past it would show.
pub(super) const fn place() -> Rect {
    Rect::new(400.0, 20.0, 380.0, 470.0)
}

/// Where a second column is drawn: the left half.
const fn left() -> Rect {
    Rect { x: 10.0, ..place() }
}

/// Surface `id` shows `view` in `at`, the pointer on nothing.
pub(super) fn show(renderer: &mut Renderer, id: u64, view: &ChangesView, at: Rect) {
    renderer.set_surface_changes(id, Some(view), at, look(ChangesHit::Outside));
}

/// The band behind an added line: opaque, so a pixel says which.
pub(super) const ADDED_BAND: Color = Color::new(0.0, 0.3, 0.0, 1.0);

/// The band behind a removed line.
pub(super) const REMOVED_BAND: Color = Color::new(0.3, 0.0, 0.0, 1.0);

/// A look whose colors are each their own, with `hover` under the
/// pointer.
pub(super) const fn look(hover: ChangesHit) -> ChangesLook {
    ChangesLook {
        added: Color::new(0.0, 1.0, 0.0, 1.0),
        added_band: ADDED_BAND,
        removed: Color::new(1.0, 0.0, 0.0, 1.0),
        removed_band: REMOVED_BAND,
        changed: Color::new(1.0, 1.0, 0.0, 1.0),
        hunk: Color::new(0.0, 1.0, 1.0, 1.0),
        hover,
    }
}

/// A modified file's header, open, with counts.
pub(super) fn header(card: usize, path: &str, selected: bool) -> ColumnRow {
    ColumnRow::Header {
        card,
        path: path.into(),
        mark: ChangeMark::Modified,
        added: 3,
        removed: 1,
        collapsed: false,
        selected,
        note: None,
    }
}

/// Line `row` of card `card`.
pub(super) fn line(
    card: usize,
    row: usize,
    kind: LineKind,
    (old, new): (Option<usize>, Option<usize>),
) -> ColumnRow {
    ColumnRow::Line {
        card,
        row,
        kind,
        old,
        new,
        text: "let x = 1;".into(),
        no_newline: false,
    }
}

/// Card `card`: its header, then `lines` lines from line `first`,
/// unchanged, added and removed by turns.
pub(super) fn card(card: usize, first: usize, lines: usize, selected: bool) -> Vec<ColumnRow> {
    let kinds = [LineKind::Context, LineKind::Added, LineKind::Removed];
    let mut rows = vec![header(card, "src/main.rs", selected)];
    for (row, kind) in (first..first + lines).zip(kinds.into_iter().cycle()) {
        rows.push(line(card, row, kind, (Some(row), Some(row))));
    }
    rows
}

/// A column of `rows`, from its top.
pub(super) fn view(rows: Vec<ColumnRow>) -> ChangesView {
    ChangesView {
        title: "Changes".into(),
        note: None,
        content_rows: rows.len(),
        rows,
        scroll_row: 0,
        digits: 3,
    }
}

/// Pixels in a line that answer the same: what they answer, the
/// first, and how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Run {
    pub(super) hit: ChangesHit,
    pub(super) from: u32,
    pub(super) len: u32,
}

impl Run {
    /// The pixel after the last.
    pub(super) const fn to(self) -> u32 {
        self.from + self.len
    }

    /// Its middle.
    pub(super) fn middle(self) -> f32 {
        num::f32_from_u32(self.from) + num::f32_from_u32(self.len) / 2.0
    }
}

/// Answers, a pixel at a time, cut into runs.
fn runs(along: impl Iterator<Item = (u32, ChangesHit)>) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (at, hit) in along {
        if let Some(run) = runs.last_mut()
            && run.hit == hit
        {
            run.len += 1;
        } else {
            runs.push(Run {
                hit,
                from: at,
                len: 1,
            });
        }
    }
    runs
}

/// What surface `id` answers across the window at height `y`.
pub(super) fn across(renderer: &Renderer, id: u64, y: f32) -> Vec<Run> {
    runs((0..WIDTH).map(|x| (x, renderer.changes_hit(id, num::f32_from_u32(x), y))))
}

/// What surface `id` answers down the window at `x`.
pub(super) fn down(renderer: &Renderer, id: u64, x: f32) -> Vec<Run> {
    runs((0..HEIGHT).map(|y| (y, renderer.changes_hit(id, x, num::f32_from_u32(y)))))
}

/// The one run of `hit` among `runs`.
#[cfg(test)]
#[track_caller]
pub(super) fn run_of(runs: &[Run], hit: ChangesHit) -> Run {
    let found: Vec<Run> = runs.iter().copied().filter(|run| run.hit == hit).collect();
    assert_eq!(found.len(), 1, "one run of {hit:?} in {runs:?}");
    found[0]
}

/// The answers of `runs` in order.
pub(super) fn hits(runs: &[Run]) -> Vec<ChangesHit> {
    runs.iter().map(|run| run.hit).collect()
}

/// The height of a row: a terminal cell's, to the pixel. The tests'
/// font has rows of whole pixels (24), so each row is exactly this
/// many pixels a sweep counts.
pub(super) const fn row_height(renderer: &Renderer) -> u32 {
    num::u32_from_f32(renderer.cell_metrics().height.round())
}

/// Down the middle of the column, each row answers as a row the
/// height of a cell, the title strip and the space under the rows
/// as the column, and beyond the rect nothing: its top edge is in
/// it, its foot is not.
#[test]
fn each_row_answers_down_the_column() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    show(&mut renderer, 1, &view(card(0, 1, 3, true)), place());
    let runs = down(&renderer, 1, 590.0);
    assert_eq!(
        hits(&runs),
        [
            ChangesHit::Outside,
            ChangesHit::Column,
            ChangesHit::Header(0),
            ChangesHit::Line(0, 1),
            ChangesHit::Line(0, 2),
            ChangesHit::Line(0, 3),
            ChangesHit::Column,
            ChangesHit::Outside,
        ],
        "{runs:?}"
    );
    let row = row_height(&renderer);
    for run in runs.get(2..6).unwrap() {
        assert_eq!(run.len, row, "{run:?} is one row high");
    }
    assert_eq!(
        (runs[1].from, runs[7].from),
        (20, 490),
        "the rect holds its top, not its foot"
    );
    assert_eq!(
        renderer.changes_hit(2, 590.0, 100.0),
        ChangesHit::Outside,
        "no surface 2"
    );
}

/// Across the selected card's header: the chevron, then the
/// copy-path and Open buttons, each a square the row's height, with
/// the header between and the column's margin either side.
#[test]
fn each_control_answers_across_the_header() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    show(&mut renderer, 1, &view(card(0, 1, 3, true)), place());
    let header = run_of(&down(&renderer, 1, 590.0), ChangesHit::Header(0));
    let runs = across(&renderer, 1, header.middle());
    assert_eq!(
        hits(&runs),
        [
            ChangesHit::Outside,
            ChangesHit::Column,
            ChangesHit::Header(0),
            ChangesHit::Chevron(0),
            ChangesHit::Header(0),
            ChangesHit::CopyPath(0),
            ChangesHit::Header(0),
            ChangesHit::Open(0),
            ChangesHit::Header(0),
            ChangesHit::Column,
            ChangesHit::Outside,
        ],
        "{runs:?}"
    );
    let row = row_height(&renderer);
    for control in [
        ChangesHit::Chevron(0),
        ChangesHit::CopyPath(0),
        ChangesHit::Open(0),
    ] {
        assert_eq!(
            run_of(&runs, control).len,
            row,
            "{control:?} is as wide as a row is high"
        );
    }
    assert_eq!(
        (runs[1].from, runs[10].from),
        (400, 780),
        "the rect holds its left edge, not its right"
    );
    let line = run_of(&down(&renderer, 1, 590.0), ChangesHit::Line(0, 2));
    let along = across(&renderer, 1, line.middle());
    assert_eq!(
        hits(&along),
        [
            ChangesHit::Outside,
            ChangesHit::Column,
            ChangesHit::Line(0, 2),
            ChangesHit::Column,
            ChangesHit::Outside
        ],
        "a line answers across the card: {along:?}"
    );
}

/// The rows the column says fit are the rows it draws when it is
/// given more: each a whole row high, the last above the foot.
#[test]
fn the_rows_that_fit_are_the_rows_drawn() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let fits = renderer.changes_rows_that_fit(place());
    assert!(fits > 3, "a column 470 pixels high holds some rows: {fits}");
    show(&mut renderer, 1, &view(card(0, 1, 40, false)), place());
    let runs = down(&renderer, 1, 590.0);
    let rows: Vec<Run> = runs
        .iter()
        .copied()
        .filter(|run| matches!(run.hit, ChangesHit::Header(_) | ChangesHit::Line(..)))
        .collect();
    assert_eq!(rows.len(), fits, "{runs:?}");
    let row = row_height(&renderer);
    assert!(
        rows.iter().all(|run| run.len == row),
        "every row whole: {rows:?}"
    );
    let last = rows.last().unwrap();
    let after = runs.iter().find(|run| run.from == last.to()).unwrap();
    assert_eq!(
        after.hit,
        ChangesHit::Column,
        "the last row ends inside the rect"
    );
    let taller = Rect {
        height: place().height + renderer.cell_metrics().height,
        ..place()
    };
    assert_eq!(
        renderer.changes_rows_that_fit(taller),
        fits + 1,
        "a row more of height holds a row more"
    );
    assert_eq!(
        renderer.changes_rows_that_fit(Rect {
            height: 0.0,
            ..place()
        }),
        0
    );
    assert_eq!(
        renderer.changes_rows_that_fit(Rect {
            height: 30.0,
            ..place()
        }),
        0,
        "no room under the title"
    );
}

/// Scrolled into a card, the app hands only the rows on screen: the
/// first answers just under the title, and the rest in order after it.
#[test]
fn a_scrolled_column_answers_its_rows_where_they_are_shown() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let fits = renderer.changes_rows_that_fit(place());
    let mut rows = card(2, 30, fits, false);
    rows.remove(0);
    let scrolled = ChangesView {
        content_rows: 100,
        scroll_row: 31,
        ..view(rows)
    };
    show(&mut renderer, 1, &scrolled, place());
    let runs = down(&renderer, 1, 590.0);
    assert_eq!(runs[1].hit, ChangesHit::Column, "the title: {runs:?}");
    let shown: Vec<ChangesHit> = (30..30 + fits)
        .map(|row| ChangesHit::Line(2, row))
        .collect();
    assert_eq!(runs.get(2..2 + fits).map(hits), Some(shown), "{runs:?}");
}

/// Two surfaces each answer for their own column; a change to one
/// leaves the other's answers as they were.
#[test]
fn two_surfaces_keep_their_own_places() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    show(&mut renderer, 3, &view(card(0, 1, 6, false)), left());
    show(&mut renderer, 9, &view(card(5, 1, 2, true)), place());
    let before = down(&renderer, 3, 200.0);
    assert!(
        hits(&before).contains(&ChangesHit::Line(0, 6)),
        "{before:?}"
    );
    assert!(hits(&down(&renderer, 9, 590.0)).contains(&ChangesHit::Line(5, 2)));
    assert_eq!(
        renderer.changes_hit(3, 590.0, 100.0),
        ChangesHit::Outside,
        "3 is not over there"
    );
    assert_eq!(
        renderer.changes_hit(9, 200.0, 100.0),
        ChangesHit::Outside,
        "nor 9 here"
    );
    show(&mut renderer, 9, &view(card(7, 1, 1, false)), place());
    assert_eq!(down(&renderer, 3, 200.0), before, "3 as it was");
    assert!(hits(&down(&renderer, 9, 590.0)).contains(&ChangesHit::Line(7, 1)));
}

/// A column goes, its places and its pixels, when its surface takes
/// it down, when its pane closes, and when the tab's panes are
/// cleared; the others stay.
#[test]
fn a_column_goes_with_its_surface_its_pane_and_the_tab() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let background = ResolvedTheme::default().background;
    let both = |renderer: &mut Renderer| {
        show(renderer, 3, &view(card(0, 1, 6, false)), left());
        show(renderer, 9, &view(card(5, 1, 6, false)), place());
    };
    let shown = |renderer: &Renderer, id: u64, at: Rect| {
        let answers = hits(&down(renderer, id, at.x + at.width / 2.0)) != [ChangesHit::Outside];
        let drawn = has_ink(&renderer.capture().unwrap(), at, background);
        assert_eq!(
            answers, drawn,
            "surface {id}: answers {answers}, drawn {drawn}"
        );
        answers
    };
    both(&mut renderer);
    assert!(shown(&renderer, 3, left()) && shown(&renderer, 9, place()));
    renderer.set_surface_changes(9, None, place(), look(ChangesHit::Outside));
    assert!(
        shown(&renderer, 3, left()) && !shown(&renderer, 9, place()),
        "9 taken down"
    );
    renderer.remove_pane(3);
    assert!(!shown(&renderer, 3, left()), "3's pane closed");
    both(&mut renderer);
    renderer.clear_panes();
    assert!(
        !shown(&renderer, 3, left()) && !shown(&renderer, 9, place()),
        "the tab's panes cleared"
    );
}
