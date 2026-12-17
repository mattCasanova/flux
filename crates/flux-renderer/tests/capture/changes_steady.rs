//! What holds still in the changes column: a line's text as the
//! column scrolls, the columns of numbers whatever digits the view
//! asks for, the words after a line with no newline as the column
//! narrows, a card's buttons as the pointer goes down it, a path's
//! letters as the pointer comes onto its card, and the GPU's lists
//! when the column is set as it was.

use super::changes::{Run, across, card, down, header, line, look, place, run_of, view};
use super::pixels::{WIDTH, menlo, renderer, rgba};
use flux_renderer::{ChangesHit, ChangesView, ColumnRow, Frame, LineKind, Renderer};
use flux_types::{Color, Rect, ResolvedTheme, num};
use std::ops::Range;

/// The pixels of `frame` in `xs` by `ys`, row by row.
fn crop(frame: &Frame, xs: Range<u32>, ys: Range<u32>) -> Vec<[u8; 4]> {
    ys.flat_map(|y| xs.clone().map(move |x| frame.pixel(x, y)))
        .collect()
}

/// The pixels of a run across the column at the height of `row`.
fn crop_of(frame: &Frame, along: Run, row: Run) -> Vec<[u8; 4]> {
    crop(frame, along.from..along.to(), row.from..row.to())
}

/// Surface 1 shows `view` with the pointer on `hover`; the frame.
#[cfg(test)]
fn shown(renderer: &mut Renderer, view: &ChangesView, hover: ChangesHit) -> Frame {
    renderer.set_surface_changes(1, Some(view), place(), look(hover));
    renderer.capture().unwrap()
}

/// The row of `hit` down the column, and its run across the column.
#[cfg(test)]
fn row_of(renderer: &Renderer, hit: ChangesHit) -> (Run, Run) {
    let row = run_of(&down(renderer, 1, 590.0), hit);
    (row, run_of(&across(renderer, 1, row.middle()), hit))
}

/// Lines 990 to 999, then the column scrolled a row: 991 to 1000.
/// The view says four digits both times, so line 995 is drawn the
/// same, pixel for pixel, a row higher: nothing on it moved.
#[test]
fn a_line_is_drawn_the_same_wherever_it_scrolls() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let mut picture = |first: usize| {
        let rows = (first..first + 10)
            .map(|at| line(0, at, LineKind::Context, (Some(at), Some(at))))
            .collect();
        let scrolled = ChangesView {
            content_rows: 100,
            scroll_row: first - 980,
            digits: 4,
            ..view(rows)
        };
        let frame = shown(&mut renderer, &scrolled, ChangesHit::Outside);
        let (row, along) = row_of(&renderer, ChangesHit::Line(0, 995));
        crop_of(&frame, along, row)
    };
    let (before, after) = (picture(990), picture(991));
    assert!(before == after, "line 995 moved as the column scrolled");
}

/// Numbers of five digits in columns of three are cut from their
/// left: 12345 and 99945 are both shown as their last two digits
/// after the mark, so their rows are drawn the same.
#[test]
fn a_number_longer_than_its_column_is_cut_from_its_left() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let numbered = |at: usize, number: Option<usize>| {
        let mut row = line(0, at, LineKind::Context, (number, None));
        if let ColumnRow::Line { text, .. } = &mut row {
            text.clear();
        }
        row
    };
    let rows = vec![
        numbered(1, Some(12_345)),
        numbered(2, Some(99_945)),
        numbered(3, None),
    ];
    let frame = shown(&mut renderer, &view(rows), ChangesHit::Outside);
    let [long, other, none] = [1, 2, 3].map(|at| {
        let (row, along) = row_of(&renderer, ChangesHit::Line(0, at));
        crop_of(&frame, along, row)
    });
    assert!(long == other, "both are shown by their last digits");
    assert!(long != none, "a number is drawn");
}

/// Lines numbered from 7 to the largest number there is, in columns
/// `digits` wide, in a column across the window, so that even the
/// widest columns of numbers fit in it.
#[cfg(test)]
fn numbered(renderer: &mut Renderer, digits: usize) -> Frame {
    let rows = [Some(7), Some(42), Some(12_345), Some(usize::MAX)]
        .into_iter()
        .enumerate()
        .map(|(at, number)| line(0, at, LineKind::Context, (number, number)))
        .collect();
    let wide = Rect {
        x: 0.0,
        width: 800.0,
        ..place()
    };
    let column = ChangesView {
        digits,
        ..view(rows)
    };
    renderer.set_surface_changes(1, Some(&column), wide, look(ChangesHit::Outside));
    renderer.capture().unwrap()
}

/// Fewer than three digits are drawn as three, and more than the
/// largest number has as that many: in a debug build too, where a
/// sum that overflows stops the program.
#[test]
fn the_columns_of_numbers_keep_between_three_digits_and_the_most() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let three = numbered(&mut renderer, 3);
    for digits in [0, 1, 2] {
        assert!(
            numbered(&mut renderer, digits).rgba == three.rgba,
            "{digits} digits are drawn as three"
        );
    }
    assert!(
        numbered(&mut renderer, 4).rgba != three.rgba,
        "four are not"
    );
    let most = usize::MAX.to_string().len();
    let widest = numbered(&mut renderer, most);
    for digits in [usize::MAX, usize::MAX / 2] {
        assert!(
            numbered(&mut renderer, digits).rgba == widest.rgba,
            "{digits} digits are drawn as {most}"
        );
    }
    assert!(
        numbered(&mut renderer, most - 1).rgba != widest.rgba,
        "one fewer is not"
    );
}

/// Card 0's header and an empty last line, with or without the words
/// that say it has no newline, in a column `width` wide.
#[cfg(test)]
fn ended(renderer: &mut Renderer, width: f32, no_newline: bool) -> Frame {
    let mut last = line(0, 1, LineKind::Added, (None, Some(7)));
    if let ColumnRow::Line {
        text,
        no_newline: said,
        ..
    } = &mut last
    {
        text.clear();
        *said = no_newline;
    }
    let column = view(vec![header(0, "a.rs", false), last]);
    let rect = Rect { width, ..place() };
    renderer.set_surface_changes(1, Some(&column), rect, look(ChangesHit::Outside));
    renderer.capture().unwrap()
}

/// As the column narrows a pixel at a time, the words after a line
/// with no newline are drawn whole, as the widest column draws them,
/// or not at all: never cut.
#[test]
fn the_no_newline_words_are_whole_or_not_drawn() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let said = ended(&mut renderer, place().width, true);
    let (row, _) = row_of(&renderer, ChangesHit::Line(0, 1));
    let unsaid = ended(&mut renderer, place().width, false);
    let ys = row.from..row.to();
    let words: Vec<u32> = (0..WIDTH)
        .filter(|x| crop(&said, *x..*x + 1, ys.clone()) != crop(&unsaid, *x..*x + 1, ys.clone()))
        .collect();
    let (first, last) = (*words.first().unwrap(), *words.last().unwrap());
    let whole = crop(&said, first..last + 1, ys.clone());
    let mut drawn = Vec::new();
    for right in first - 20..last + 20 {
        let width = num::f32_from_u32(right) - place().x;
        let said = ended(&mut renderer, width, true);
        let unsaid = ended(&mut renderer, width, false);
        if crop(&said, 0..WIDTH, ys.clone()) != crop(&unsaid, 0..WIDTH, ys.clone()) {
            assert!(
                crop(&said, first..last + 1, ys.clone()) == whole,
                "a column {width} wide draws the words cut"
            );
            drawn.push(right);
        }
    }
    assert!(
        drawn.contains(&(last + 19)),
        "a column wide enough draws the words"
    );
    assert!(
        !drawn.contains(&(first - 20)),
        "a column too narrow does not"
    );
}

/// The pointer goes down a card a row at a time, and the app hands
/// back what it is over, as it will: at every row of the card its
/// header's buttons are drawn as with the pointer on the header.
#[test]
fn the_buttons_stay_while_the_pointer_goes_down_a_card() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let mut rows = card(0, 1, 2, false);
    rows.insert(
        1,
        ColumnRow::Hunk {
            card: 0,
            text: "@@ -1,2 +1,2 @@".into(),
        },
    );
    rows.push(ColumnRow::Fold { card: 0, hidden: 9 });
    rows.push(ColumnRow::More {
        card: 0,
        left_out: 4,
    });
    rows.extend([ColumnRow::Gap, header(1, "src/b.rs", false)]);
    let shown_rows = view(rows);
    let frame = shown(&mut renderer, &shown_rows, ChangesHit::Header(0));
    let header_row = run_of(&down(&renderer, 1, 590.0), ChangesHit::Header(0));
    let runs = across(&renderer, 1, header_row.middle());
    let buttons = [ChangesHit::CopyPath(0), ChangesHit::Open(0)].map(|hit| run_of(&runs, hit));
    let squares = |frame: &Frame| buttons.map(|button| crop_of(frame, button, header_row));
    let lit = squares(&frame);
    let column = down(&renderer, 1, 590.0);
    let answers: Vec<ChangesHit> = column.iter().map(|run| run.hit).collect();
    assert_eq!(
        answers.get(2..9),
        Some(
            &[
                ChangesHit::Header(0),
                ChangesHit::Hunk(0),
                ChangesHit::Line(0, 1),
                ChangesHit::Line(0, 2),
                ChangesHit::Fold(0),
                ChangesHit::More(0),
                ChangesHit::Column,
            ][..]
        ),
        "down the card: {column:?}"
    );
    for row in column.get(3..8).unwrap() {
        let frame = shown(&mut renderer, &shown_rows, row.hit);
        assert!(
            squares(&frame) == lit,
            "the buttons with the pointer on {:?}",
            row.hit
        );
    }
}

/// How much of `text`'s color each column of pixels in `xs` holds at
/// most, on the header row `row` below its hair: 0 for none of it,
/// 1 for a letter's whole stroke. Read on the band's color, so it is
/// the same on any band.
#[cfg(test)]
fn coverage(frame: &Frame, xs: Range<u32>, row: Run, text: [u8; 4]) -> Vec<f32> {
    let band = frame.pixel(xs.start + 1, row.from + row.len / 2);
    let channel = (0..3)
        .max_by_key(|at| text[*at].abs_diff(band[*at]))
        .unwrap();
    let ground = f32::from(band[channel]);
    let span = f32::from(text[channel]) - ground;
    xs.map(|x| {
        (row.from + 2..row.to())
            .map(|y| (f32::from(frame.pixel(x, y)[channel]) - ground) / span)
            .fold(0.0, f32::max)
    })
    .collect()
}

/// A path too long for its header is cut the same with the pointer
/// on its card or off it: the buttons' room is kept on every card, so
/// no letter moves when they come.
#[test]
fn the_pointer_on_a_card_moves_no_letter_of_its_path() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let path = "crates/flux-renderer/src/ui/changes/layout/a/path/too/long/for/it.rs";
    let rows = view(vec![header(0, path, false)]);
    let hovered = shown(&mut renderer, &rows, ChangesHit::Header(0));
    let row = run_of(&down(&renderer, 1, 590.0), ChangesHit::Header(0));
    let runs = across(&renderer, 1, row.middle());
    let copy = run_of(&runs, ChangesHit::CopyPath(0));
    let start = runs
        .iter()
        .find(|run| run.hit == ChangesHit::Header(0))
        .unwrap();
    let off = shown(&mut renderer, &rows, ChangesHit::Outside);
    let letters = start.from..copy.from;
    let text = rgba(ResolvedTheme::default().ui.input_text);
    let moved = coverage(&hovered, letters.clone(), row, text)
        .into_iter()
        .zip(coverage(&off, letters.clone(), row, text))
        .position(|(on, off)| (on - off).abs() > 0.1);
    assert_eq!(
        moved, None,
        "the path's letters stay where they are, from {letters:?}"
    );
    assert_eq!(
        renderer.changes_hit(1, copy.middle(), row.middle()),
        ChangesHit::Header(0),
        "where no button is shown, the header answers"
    );
}

/// A change to the screen a column is drawn on.
type Change = fn(&mut Renderer);

/// A column set again as it was sends nothing to the GPU and leaves
/// the frame as it was. A change to its view, rect or look, or to the
/// screen it is drawn on, draws it again, and once only.
#[test]
fn a_column_set_as_it_was_sends_nothing() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let shown_rows = view(card(0, 1, 3, false));
    let frame = shown(&mut renderer, &shown_rows, ChangesHit::Outside);
    let mut sent = renderer.changes_sent();
    let mut again = |renderer: &mut Renderer, rect: Rect, hover: ChangesHit| {
        renderer.set_surface_changes(1, Some(&shown_rows), rect, look(hover));
        let now = renderer.changes_sent();
        std::mem::replace(&mut sent, now) != now
    };
    let (hover, narrower) = (
        ChangesHit::Header(0),
        Rect {
            width: 379.0,
            ..place()
        },
    );
    assert!(
        !again(&mut renderer, place(), ChangesHit::Outside),
        "as it was"
    );
    let now = renderer.capture().unwrap();
    assert!(now.rgba == frame.rgba, "the frame too");
    assert!(again(&mut renderer, place(), hover), "a hover");
    assert!(again(&mut renderer, narrower, hover), "a rect");
    let changes: [(&str, Change); 4] = [
        ("a scale", |renderer| renderer.set_ui_scale(2.0)),
        ("the theme's colours", |renderer| {
            let mut ui = ResolvedTheme::default().ui;
            ui.popup_bg = Color::new(0.2, 0.1, 0.3, 1.0);
            renderer.set_ui_theme(ui);
        }),
        ("the clear colour", |renderer| {
            renderer.set_clear_color(Color::new(0.1, 0.3, 0.2, 1.0));
        }),
        ("glyphs gone stale", |renderer| {
            renderer.rebuild_font(menlo(20.0)).unwrap();
        }),
    ];
    for (what, change) in changes {
        change(&mut renderer);
        assert!(again(&mut renderer, narrower, hover), "{what}");
        assert!(
            !again(&mut renderer, narrower, hover),
            "{what}, then as it was"
        );
    }
    renderer.set_surface_changes(2, None, place(), look(ChangesHit::Outside));
    assert!(!again(&mut renderer, narrower, hover), "none for none");
}

/// A font change makes every column's glyphs stale, not one: each is
/// drawn again the next time it is set.
#[test]
fn a_font_change_draws_every_column_again() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let rows = view(card(0, 1, 3, false));
    let left = Rect { x: 10.0, ..place() };
    let surfaces = [(1, left), (2, place())];
    for (id, rect) in surfaces {
        renderer.set_surface_changes(id, Some(&rows), rect, look(ChangesHit::Outside));
    }
    renderer.rebuild_font(menlo(20.0)).unwrap();
    for (id, rect) in surfaces {
        let before = renderer.changes_sent();
        renderer.set_surface_changes(id, Some(&rows), rect, look(ChangesHit::Outside));
        assert_ne!(
            renderer.changes_sent(),
            before,
            "surface {id} is drawn again"
        );
    }
}
