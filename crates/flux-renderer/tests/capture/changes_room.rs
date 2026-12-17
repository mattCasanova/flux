//! The changes column keeps to its rect at every width, on the
//! screens Flux runs on: nothing is drawn outside the rect, and inside
//! it a pixel answers for a card exactly where a card's row is drawn.
//! A rect with no room draws nothing and answers nothing.

use super::changes::look;
use super::pixels::{HEIGHT, WIDTH, menlo, renderer_at};
use flux_renderer::{
    ChangeMark, ChangesHit, ChangesView, ColumnRow, Frame, LineKind, PaneView, Renderer,
};
use flux_types::{CellData, Color, Rect, TerminalGrid, num};

pub(super) const MAGENTA: Color = Color::new(1.0, 0.0, 1.0, 1.0);

/// The window's background, which the column is drawn on: a color
/// nothing on a card can blend to (its red is never 0), so a pixel
/// of a card is never taken for the ground.
const GROUND: Color = Color::new(0.0, 0.0, 1.0, 1.0);

/// What the pointer is on while the sweep draws: the chevron of a
/// card that is not selected, so that card shows its buttons too.
const HOVER: ChangesHit = ChangesHit::Chevron(2);

/// A pane of magenta over the whole window, under the column, so
/// what the column paints shows, its ground too.
pub(super) fn backdrop(renderer: &mut Renderer) {
    let cell = renderer.cell_metrics();
    let count =
        |pixels: u32, size: f32| num::usize_from_f32((num::f32_from_u32(pixels) / size).ceil()) + 1;
    let mut grid = TerminalGrid::new(count(WIDTH, cell.width), count(HEIGHT, cell.height));
    grid.cells.fill(CellData {
        character: ' ',
        fg: MAGENTA,
        bg: MAGENTA,
        ..CellData::default()
    });
    let pane = PaneView {
        origin: [0.0, 0.0],
        bottom_anchor: false,
        show_cursor: false,
        drives_clear_color: false,
        headings: super::cells::heading_look(),
        edge: super::cells::NO_ROOM,
    };
    renderer.set_pane_grid(9999, &grid, pane);
}

/// A header of card `card`.
fn header(card: usize, path: &str, (selected, note): (bool, Option<&str>)) -> ColumnRow {
    ColumnRow::Header {
        card,
        path: path.into(),
        mark: ChangeMark::Modified,
        added: 12,
        removed: 3,
        collapsed: false,
        selected,
        note: note.map(Into::into),
    }
}

/// Line `row` of card 0.
fn line(row: usize, kind: LineKind, (old, new): (Option<usize>, Option<usize>)) -> ColumnRow {
    ColumnRow::Line {
        card: 0,
        row,
        kind,
        old,
        new,
        text: "    let x = 1;".into(),
        no_newline: false,
    }
}

/// Every kind of row a card has: a header with a note, a hunk,
/// numbers of three and four digits and the largest there is, an
/// empty last line with no newline, a fold; the selected card's
/// header, and last a hovered card with words in its last row. The
/// columns of numbers are `digits` wide.
fn rows_view(digits: usize) -> ChangesView {
    let path = "crates/flux-renderer/src/ui/changes.rs";
    let rows = vec![
        header(0, path, (false, Some("git said: fatal: bad object"))),
        ColumnRow::Hunk {
            card: 0,
            text: "@@ -998,4 +998,5 @@ fn main() {".into(),
        },
        line(1, LineKind::Context, (Some(998), Some(998))),
        line(2, LineKind::Removed, (Some(999), None)),
        line(3, LineKind::Added, (None, Some(usize::MAX))),
        ColumnRow::Line {
            card: 0,
            row: 4,
            kind: LineKind::Added,
            old: None,
            new: Some(1000),
            text: String::new(),
            no_newline: true,
        },
        ColumnRow::Fold {
            card: 0,
            hidden: 12,
        },
        ColumnRow::Gap,
        header(1, "src/main.rs", (true, None)),
        ColumnRow::Gap,
        header(2, "a/b.rs", (false, None)),
        ColumnRow::More {
            card: 2,
            left_out: 40,
        },
    ];
    ChangesView {
        title: "3 files · +36 \u{2212}9".into(),
        note: None,
        content_rows: rows.len(),
        rows,
        scroll_row: 0,
        digits,
    }
}

/// The same column scrolled, under a group's name: its scrollbar
/// shows.
fn scrolled_view() -> ChangesView {
    let mut rows = rows_view(4).rows;
    rows.insert(
        0,
        ColumnRow::Group {
            name: "Not staged".into(),
            count: 3,
        },
    );
    rows.pop();
    ChangesView {
        content_rows: 100,
        scroll_row: 5,
        rows,
        ..rows_view(4)
    }
}

/// A column with no rows: its note in the middle, under an icon.
fn empty_view() -> ChangesView {
    ChangesView {
        title: "Changes".into(),
        note: Some("Nothing has changed since the last commit.".into()),
        ..ChangesView::default()
    }
}

/// `view`'s strip alone: its title, no rows, no note.
fn strip_of(view: &ChangesView) -> ChangesView {
    ChangesView {
        title: view.title.clone(),
        ..ChangesView::default()
    }
}

/// Surface 1 shows `view` in `rect`, and the frame it makes.
#[cfg(test)]
fn shown(renderer: &mut Renderer, view: &ChangesView, rect: Rect) -> Frame {
    renderer.set_surface_changes(1, Some(view), rect, look(HOVER));
    renderer.capture().unwrap()
}

/// The pixels inside `rect` along one axis: from the first whose
/// middle is in it to the one after the last, no further than `most`.
fn along(from: f32, size: f32, most: u32) -> std::ops::Range<u32> {
    let first = num::u32_from_f32((from - 0.5).ceil().max(0.0)).min(most);
    let end = num::u32_from_f32((from + size - 0.5).ceil().max(0.0)).min(most);
    first..end.max(first)
}

/// The bytes of pixel (`x`, `y`) in `frame`.
#[cfg(test)]
pub(super) fn pixel(frame: &Frame, x: u32, y: u32) -> &[u8] {
    let at = usize::try_from((y * WIDTH + x) * 4).unwrap();
    &frame.rgba[at..at + 4]
}

/// The pixels of `frame` outside `rect` that are not those of `bare`:
/// how many rows hold one, and the first such row.
#[cfg(test)]
pub(super) fn outside_changed(frame: &Frame, bare: &Frame, rect: Rect) -> (usize, Option<u32>) {
    let (xs, ys) = (
        along(rect.x, rect.width, WIDTH),
        along(rect.y, rect.height, HEIGHT),
    );
    let row_bytes = usize::try_from(WIDTH * 4).unwrap();
    let byte = |x: u32| usize::try_from(x * 4).unwrap();
    let mut changed = (0, None);
    for y in 0..HEIGHT {
        let at = usize::try_from(y).unwrap() * row_bytes;
        let (a, b) = (
            &frame.rgba[at..at + row_bytes],
            &bare.rgba[at..at + row_bytes],
        );
        let same = if ys.contains(&y) && !xs.is_empty() {
            let (left, right) = (byte(xs.start), byte(xs.end));
            a[..left] == b[..left] && a[right..] == b[right..]
        } else {
            a == b
        };
        if !same {
            changed.0 += 1;
            changed.1 = changed.1.or(Some(y));
        }
    }
    changed
}

/// The pixels inside `rect`, row by row.
pub(super) fn pixels_in(rect: Rect) -> impl Iterator<Item = (u32, u32)> {
    let xs = along(rect.x, rect.width, WIDTH);
    let ys = along(rect.y, rect.height, HEIGHT);
    ys.flat_map(move |y| xs.clone().map(move |x| (x, y)))
}

/// Inside `rect`, the pixels where what surface 1 answers does not
/// agree with what is drawn: a card's answer where `frame` is as
/// `strip` (the column with no rows) left it, or the column's where a
/// row was drawn. How many, and the first, with its answer.
fn disagree(
    renderer: &Renderer,
    (frame, strip): (&Frame, &Frame),
    rect: Rect,
) -> (usize, Option<(u32, u32, ChangesHit)>) {
    let mut found = (0, None);
    for (x, y) in pixels_in(rect) {
        let hit = renderer.changes_hit(1, num::f32_from_u32(x) + 0.5, num::f32_from_u32(y) + 0.5);
        let on_card = !matches!(hit, ChangesHit::Column | ChangesHit::Outside);
        let drawn = pixel(frame, x, y) != pixel(strip, x, y);
        if hit == ChangesHit::Outside || on_card != drawn {
            found.0 += 1;
            found.1 = found.1.or(Some((x, y, hit)));
        }
    }
    found
}

/// The checks of one width on one screen: the window with no column,
/// and with the strip of [`rows_view`] alone.
struct Sweep<'a> {
    renderer: &'a mut Renderer,
    bare: &'a Frame,
    strip: Frame,
    rect: Rect,
    what: String,
}

impl Sweep<'_> {
    /// `view` draws nothing outside the rect, and, when `answers`,
    /// answers for a card inside it exactly where a row is drawn.
    fn check(&mut self, name: &str, view: &ChangesView, answers: bool) {
        let frame = shown(self.renderer, view, self.rect);
        let (count, first) = outside_changed(&frame, self.bare, self.rect);
        assert_eq!(
            count, 0,
            "{} {name}: {count} rows of pixels changed outside the rect, the first {first:?}",
            self.what
        );
        if answers {
            let (count, first) = disagree(self.renderer, (&frame, &self.strip), self.rect);
            assert_eq!(
                count, 0,
                "{} {name}: {count} pixels answer other than what is drawn, the first {first:?}",
                self.what
            );
        }
    }

    /// The empty column draws nothing outside the rect, and answers
    /// only as the column inside it.
    fn check_empty(&mut self) {
        let frame = shown(self.renderer, &empty_view(), self.rect);
        let (count, first) = outside_changed(&frame, self.bare, self.rect);
        assert_eq!(count, 0, "{} empty: first {first:?}", self.what);
        let other = pixels_in(self.rect).find(|(x, y)| {
            let at = (num::f32_from_u32(*x) + 0.5, num::f32_from_u32(*y) + 0.5);
            self.renderer.changes_hit(1, at.0, at.1) != ChangesHit::Column
        });
        assert_eq!(
            other, None,
            "{} empty: answers other than the column",
            self.what
        );
    }
}

/// From no width to 40 cells, a cell at a time, on a screen of
/// `scale` with the terminal's font `font` pixels high: the column,
/// scrolled or not, with numbers of any size, and empty.
#[cfg(test)]
fn sweep(font: f32, scale: f32) {
    let Some(mut renderer) = renderer_at(menlo(font), scale) else {
        return;
    };
    renderer.set_clear_color(GROUND);
    backdrop(&mut renderer);
    let bare = renderer.capture().unwrap();
    let cell = renderer.cell_metrics();
    let height = (40.0 * scale).round() + 12.0 * cell.height;
    for cells in 0..=40u16 {
        let rect = Rect::new(100.0, 30.0, f32::from(cells) * cell.width, height);
        let strip = shown(&mut renderer, &strip_of(&rows_view(4)), rect);
        let mut sweep = Sweep {
            renderer: &mut renderer,
            bare: &bare,
            strip,
            rect,
            what: format!("menlo {font} at {scale}x, {cells} cells"),
        };
        sweep.check("rows", &rows_view(4), true);
        sweep.check("rows, 20 digits", &rows_view(20), true);
        sweep.check("scrolled", &scrolled_view(), false);
        sweep.check_empty();
    }
}

#[test]
fn a_column_keeps_to_its_rect_at_every_width() {
    sweep(20.0, 1.0);
}

#[test]
fn a_column_keeps_to_its_rect_at_every_width_at_1_25x() {
    sweep(20.0, 1.25);
}

#[test]
fn a_column_keeps_to_its_rect_at_every_width_at_2x() {
    sweep(20.0, 2.0);
}

/// An 8-point font on a 2x screen: its rows are shorter than a line
/// of the UI's small words, which are set in the terminal's font.
#[test]
fn a_column_keeps_to_its_rect_at_every_width_with_a_small_font() {
    sweep(16.0, 2.0);
}

/// A rect with no width or no height, or not a number, is a mistake:
/// it draws nothing, takes down the column it had, and answers
/// nothing anywhere.
#[test]
fn a_rect_with_no_room_draws_nothing() {
    let Some(mut renderer) = renderer_at(menlo(20.0), 1.0) else {
        return;
    };
    backdrop(&mut renderer);
    let bare = renderer.capture().unwrap();
    let good = Rect::new(250.0, 60.0, 300.0, 400.0);
    for bad in [
        Rect { width: 0.0, ..good },
        Rect {
            height: 0.0,
            ..good
        },
        Rect {
            width: -50.0,
            ..good
        },
        Rect {
            width: -50.0,
            height: -50.0,
            ..good
        },
        Rect {
            x: f32::NAN,
            ..good
        },
        Rect {
            height: f32::INFINITY,
            ..good
        },
    ] {
        shown(&mut renderer, &rows_view(4), good);
        let frame = shown(&mut renderer, &rows_view(4), bad);
        assert!(frame.rgba == bare.rgba, "{bad:?} draws nothing");
        let answer = (0..HEIGHT).step_by(4).find_map(|y| {
            (0..WIDTH).step_by(4).find_map(|x| {
                let hit = renderer.changes_hit(1, num::f32_from_u32(x), num::f32_from_u32(y));
                (hit != ChangesHit::Outside).then_some((x, y, hit))
            })
        });
        assert_eq!(answer, None, "{bad:?} answers nothing");
        assert_eq!(
            renderer.changes_rows_that_fit(bad),
            0,
            "{bad:?} fits no row"
        );
    }
}
