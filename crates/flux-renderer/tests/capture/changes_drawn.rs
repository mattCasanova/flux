//! The changes column's pixels: a path cut from its start, the
//! gutter's old and new numbers, each kind of line's band, nothing
//! below the foot, and the buttons on the cards that have them. Each
//! row is found by where the column answers for it.

use super::changes::{
    ADDED_BAND, REMOVED_BAND, Run, across, card, down, header, hits, line, look, place, run_of,
    show, view,
};
use super::pixels::{close, has_color, has_ink, rgba};
use flux_renderer::{ChangesHit, ColumnRow, Frame, LineKind};
use flux_types::{Color, Rect, ResolvedTheme, num};
use std::ops::Range;

/// The pixels of `run` from `from` to `to` of the way along it.
fn part(run: Run, from: f32, to: f32) -> Range<u32> {
    let at =
        |share: f32| run.from + num::u32_from_f32((num::f32_from_u32(run.len) * share).round());
    at(from)..at(to)
}

/// The first x in `xs` with a pixel in `ys` that is not `ground`.
fn first_ink(frame: &Frame, xs: Range<u32>, ys: &Range<u32>, ground: [u8; 4]) -> Option<u32> {
    xs.into_iter()
        .find(|&x| ys.clone().any(|y| !close(frame.pixel(x, y), ground)))
}

/// A path too long for its header keeps its end, the file's name:
/// the right half of the path shows the tall letters at its end, not
/// the low strokes at its start.
#[test]
fn a_path_too_long_keeps_its_end() {
    let Some(mut renderer) = super::pixels::renderer() else {
        return;
    };
    let path = format!("{}/{}", "_".repeat(60), "M".repeat(10));
    let mut row = header(0, &path, false);
    if let ColumnRow::Header { added, removed, .. } = &mut row {
        (*added, *removed) = (0, 0);
    }
    show(&mut renderer, 1, &view(vec![row]), place());
    let frame = renderer.capture().unwrap();
    let band = run_of(&down(&renderer, 1, 590.0), ChangesHit::Header(0));
    let runs = across(&renderer, 1, band.middle());
    let chevron = run_of(&runs, ChangesHit::Chevron(0));
    let end = runs
        .iter()
        .rfind(|run| run.hit == ChangesHit::Header(0))
        .unwrap()
        .to();
    let ground = frame.pixel(end - 2, band.to() - 2);
    let right_half = u32::midpoint(chevron.to(), end)..end - 8;
    assert!(
        first_ink(&frame, right_half, &part(band, 0.3, 0.55), ground).is_some(),
        "the path's last letters stand in the right half of {band:?}"
    );
}

/// The gutter: a removed line's old number stands left of where an
/// added line's new number does, a few cells apart.
#[test]
fn the_gutter_puts_old_numbers_left_of_new() {
    let Some(mut renderer) = super::pixels::renderer() else {
        return;
    };
    let mut rows = vec![header(0, "src/main.rs", false)];
    for (at, kind, numbers) in [
        (1, LineKind::Removed, (Some(8), None)),
        (2, LineKind::Added, (None, Some(8))),
    ] {
        let mut row = line(0, at, kind, numbers);
        if let ColumnRow::Line { text, .. } = &mut row {
            text.clear();
        }
        rows.push(row);
    }
    show(&mut renderer, 1, &view(rows), place());
    let frame = renderer.capture().unwrap();
    let column = down(&renderer, 1, 590.0);
    let number = |at: usize, band: Color| {
        let row = run_of(&column, ChangesHit::Line(0, at));
        let along = run_of(&across(&renderer, 1, row.middle()), ChangesHit::Line(0, at));
        first_ink(
            &frame,
            along.from..along.to(),
            &part(row, 0.25, 0.75),
            rgba(band),
        )
        .unwrap()
    };
    let (old, new) = (number(1, REMOVED_BAND), number(2, ADDED_BAND));
    let cell = renderer.cell_metrics().width;
    assert!(
        num::f32_from_u32(old) + 2.0 * cell < num::f32_from_u32(new),
        "the old number at {old} stands cells left of the new at {new}"
    );
}

/// An added line lies on the added band, a removed one on the
/// removed band, an unchanged one on neither.
#[test]
fn each_kind_of_line_has_its_band() {
    let Some(mut renderer) = super::pixels::renderer() else {
        return;
    };
    show(&mut renderer, 1, &view(card(0, 1, 3, false)), place());
    let frame = renderer.capture().unwrap();
    let column = down(&renderer, 1, 590.0);
    let band_of = |at: usize| {
        let row = run_of(&column, ChangesHit::Line(0, at));
        let along = run_of(&across(&renderer, 1, row.middle()), ChangesHit::Line(0, at));
        frame.pixel(along.from + 1, num::u32_from_f32(row.middle()))
    };
    let (context, added, removed) = (band_of(1), band_of(2), band_of(3));
    assert!(close(added, rgba(ADDED_BAND)), "added on {added:?}");
    assert!(close(removed, rgba(REMOVED_BAND)), "removed on {removed:?}");
    assert!(
        !close(context, rgba(ADDED_BAND)) && !close(context, rgba(REMOVED_BAND)),
        "unchanged on neither: {context:?}"
    );
}

/// Given more rows than fit, the column draws none past its foot:
/// below it the window is as it was, while the last row is drawn.
#[test]
fn nothing_is_drawn_below_the_foot() {
    let Some(mut renderer) = super::pixels::renderer() else {
        return;
    };
    let rows: Vec<ColumnRow> = (1..60)
        .map(|at| line(0, at, LineKind::Added, (None, Some(at))))
        .collect();
    show(&mut renderer, 1, &view(rows), place());
    let frame = renderer.capture().unwrap();
    let last = *down(&renderer, 1, 590.0)
        .iter()
        .rfind(|run| matches!(run.hit, ChangesHit::Line(..)))
        .unwrap();
    assert!(
        has_color(
            &frame,
            [500.0, num::f32_from_u32(last.from)],
            [100.0, 4.0],
            ADDED_BAND
        ),
        "the last row is drawn: {last:?}"
    );
    let foot = place().y + place().height;
    let below = Rect::new(place().x, foot, place().width, 600.0 - foot);
    assert!(
        !has_ink(&frame, below, ResolvedTheme::default().background),
        "nothing below {foot}"
    );
}

/// The selected card and the hovered one show the copy-path and Open
/// buttons, with an icon on each; another card shows none.
#[test]
fn buttons_show_on_the_selected_and_hovered_cards() {
    let Some(mut renderer) = super::pixels::renderer() else {
        return;
    };
    let rows = vec![
        header(0, "src/a.rs", true),
        header(1, "src/b.rs", false),
        header(2, "src/c.rs", false),
    ];
    renderer.set_surface_changes(1, Some(&view(rows)), place(), look(ChangesHit::Header(1)));
    let frame = renderer.capture().unwrap();
    let column = down(&renderer, 1, 590.0);
    for (at, shows) in [(0, true), (1, true), (2, false)] {
        let row = run_of(&column, ChangesHit::Header(at));
        let runs = across(&renderer, 1, row.middle());
        let found = hits(&runs);
        let buttons = [ChangesHit::CopyPath(at), ChangesHit::Open(at)];
        assert_eq!(
            buttons.map(|button| found.contains(&button)),
            [shows; 2],
            "card {at}: {runs:?}"
        );
        if shows {
            let middle = num::u32_from_f32(row.middle());
            for button in buttons.map(|button| run_of(&runs, button)) {
                let ground = frame.pixel(button.from + 1, middle);
                let icon = first_ink(
                    &frame,
                    button.from..button.to(),
                    &part(row, 0.2, 0.8),
                    ground,
                );
                assert!(icon.is_some(), "card {at}: an icon on {button:?}");
            }
        }
    }
}
