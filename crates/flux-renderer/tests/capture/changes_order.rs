//! Where the changes column lies among what else is drawn, and what
//! of an old draw it keeps: it covers the panes under it with its own
//! ground, the frames lie over it, a column set again answers only
//! for what it now shows, and a chevron answers over its icon.

use super::changes::{across, card, down, header, hits, place, run_of, show, view};
use super::changes_room::{MAGENTA, backdrop};
use super::pixels::{close, renderer, rgba, span_of};
use flux_renderer::{ChangesHit, ColumnRow, Frame, Renderer};
use flux_types::{Color, Rect, ResolvedTheme, num};

/// The pixels inside `rect`, a row at a time.
fn pixels_in(rect: Rect) -> impl Iterator<Item = (u32, u32)> {
    let span = |from: f32, size: f32| num::u32_from_f32(from)..num::u32_from_f32(from + size);
    let xs = span(rect.x, rect.width);
    span(rect.y, rect.height).flat_map(move |y| xs.clone().map(move |x| (x, y)))
}

/// A column of three cards, with gaps between them.
fn three_cards() -> Vec<ColumnRow> {
    let mut rows = card(0, 1, 3, false);
    for (at, first) in [(1, 10), (2, 20)] {
        rows.push(ColumnRow::Gap);
        rows.extend(card(at, first, 2, false));
    }
    rows
}

/// Set again with fewer cards, a column answers for none of those it
/// no longer shows, anywhere.
#[test]
fn a_column_set_again_answers_only_for_what_it_shows() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    show(&mut renderer, 1, &view(three_cards()), place());
    show(&mut renderer, 1, &view(card(0, 1, 2, false)), place());
    let stale = pixels_in(place()).find_map(|(x, y)| {
        let hit = renderer.changes_hit(1, num::f32_from_u32(x), num::f32_from_u32(y));
        let gone = match hit {
            ChangesHit::Line(card, row) => card > 0 || row > 2,
            ChangesHit::Header(card)
            | ChangesHit::Chevron(card)
            | ChangesHit::Open(card)
            | ChangesHit::CopyPath(card)
            | ChangesHit::Hunk(card)
            | ChangesHit::Fold(card)
            | ChangesHit::More(card) => card > 0,
            ChangesHit::Column | ChangesHit::Outside => false,
        };
        gone.then_some((x, y, hit))
    });
    assert_eq!(stale, None, "an answer of the last draw");
}

/// A pane under a column does not show through it anywhere: the
/// column paints its own ground in its pads and gaps, and lies over
/// the pane's cells.
#[test]
fn a_pane_under_a_column_does_not_show_through() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    backdrop(&mut renderer);
    show(&mut renderer, 1, &view(three_cards()), place());
    let frame = renderer.capture().unwrap();
    let through = pixels_in(place()).find(|(x, y)| close(frame.pixel(*x, *y), rgba(MAGENTA)));
    assert_eq!(through, None, "the pane shows through the column");
}

/// The frames, a divider down through a column here, are painted
/// over it: the divider's line is whole across the column.
#[test]
fn the_frames_are_painted_over_a_column() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let line = Color::new(1.0, 0.5, 0.0, 1.0);
    renderer.set_ui_theme(flux_types::UiColors {
        divider: line,
        ..ResolvedTheme::default().ui
    });
    let window = Rect::new(0.0, 0.0, 800.0, 600.0);
    let gutter = Rect::new(586.0, 0.0, 8.0, 600.0);
    renderer.set_pane_frames(&[gutter], None, window, window);
    let (x, last) = span_of(&renderer.capture().unwrap(), line).unwrap();
    assert_eq!(x, last, "a line one pixel wide");
    show(&mut renderer, 1, &view(three_cards()), place());
    let frame = renderer.capture().unwrap();
    let (top, foot) = (place().y, place().y + place().height);
    let covered = (num::u32_from_f32(top)..num::u32_from_f32(foot))
        .find(|y| !close(frame.pixel(x, *y), rgba(line)));
    assert_eq!(covered, None, "the column covers the divider at x {x}");
}

/// The columns of pixels in `xs` at the header row `ys` with
/// something on the band, grouped where they touch.
fn inked(frame: &Frame, xs: std::ops::Range<u32>, ys: &std::ops::Range<u32>) -> Vec<(u32, u32)> {
    let band = frame.pixel(xs.start, ys.start + 2);
    let mut groups: Vec<(u32, u32)> = Vec::new();
    for x in xs {
        if !ys.clone().any(|y| !close(frame.pixel(x, y), band)) {
            continue;
        }
        match groups.last_mut() {
            Some((_, end)) if *end == x => *end = x + 1,
            _ => groups.push((x, x + 1)),
        }
    }
    groups
}

/// Across a header, the first ink is the chevron's icon and the next
/// the mark's letter: the icon answers as the chevron, the letter as
/// the header.
#[test]
fn a_chevron_answers_over_its_icon_not_over_the_mark() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    show(
        &mut renderer,
        1,
        &view(vec![header(0, "src/main.rs", false)]),
        place(),
    );
    let frame = renderer.capture().unwrap();
    let row = run_of(&down(&renderer, 1, 590.0), ChangesHit::Header(0));
    let runs = across(&renderer, 1, row.middle());
    let start = runs
        .iter()
        .find(|run| run.hit == ChangesHit::Header(0))
        .unwrap();
    // Under the hair at the band's top.
    let ys = row.from + 2..row.to();
    let groups = inked(&frame, start.from..start.from + 80, &ys);
    let [icon, letter, ..] = groups[..] else {
        panic!("an icon and a letter: {groups:?}");
    };
    let answers = |(from, to): (u32, u32)| -> Vec<ChangesHit> {
        (from..to)
            .map(|x| renderer.changes_hit(1, num::f32_from_u32(x) + 0.5, row.middle()))
            .collect()
    };
    assert!(
        answers(icon)
            .iter()
            .all(|hit| *hit == ChangesHit::Chevron(0)),
        "the icon at {icon:?}: {runs:?}"
    );
    assert!(
        answers(letter)
            .iter()
            .all(|hit| *hit == ChangesHit::Header(0)),
        "the letter at {letter:?}: {:?}",
        hits(&runs)
    );
}

/// The column of each surface goes when its pane is removed, and no
/// other.
#[test]
fn a_removed_pane_takes_its_own_column_only() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let left = Rect { x: 10.0, ..place() };
    show(&mut renderer, 3, &view(card(0, 1, 2, false)), left);
    show(&mut renderer, 9, &view(card(5, 1, 2, false)), place());
    renderer.remove_pane(3);
    let answers = |renderer: &Renderer, id: u64, at: Rect| {
        hits(&down(renderer, id, at.x + at.width / 2.0)) != [ChangesHit::Outside]
    };
    assert!(!answers(&renderer, 3, left), "3 is gone");
    assert!(answers(&renderer, 9, place()), "9 stays");
    let frame = renderer.capture().unwrap();
    let ground = rgba(ResolvedTheme::default().background);
    let drawn = |at: Rect| pixels_in(at).any(|(x, y)| !close(frame.pixel(x, y), ground));
    assert!(!drawn(left) && drawn(place()), "3 is not drawn, 9 is");
}
