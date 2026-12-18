//! A name being typed in a row of the sidebar: where the text cursor
//! is drawn, that the field stays in its row, and that a row being
//! named has no close button.

use super::pixels::{close, renderer, rgba};
use super::sidebar::{full, tab};
use flux_renderer::{NameField, Renderer, SidebarHit, SidebarList, TabStatus};
use flux_types::{ResolvedTheme, num};

/// The panel's width, in pixels, on a 2x screen.
const WIDTH: f32 = 460.0;

/// Three tabs, the first in front and the second's name being typed
/// as `field` says (`None`: none), drawn with row `hovered` under the
/// pointer. (Not the row in front: its icon may be the ring's color.)
fn draw(renderer: &mut Renderer, field: Option<(&str, usize)>, hovered: Option<usize>) {
    let rows = ["flux", "api", "web"].map(|title| tab(title, TabStatus::Idle));
    let list = SidebarList {
        name_field: field.map(|(text, caret)| NameField {
            row: 1,
            text: text.into(),
            caret,
        }),
        ..SidebarList::of_tabs(rows.to_vec())
    };
    super::sidebar::show(renderer, &list, 0, hovered, full(WIDTH));
}

/// Where row 1, the row named, was last drawn: its first line of
/// pixels, and the first line past it.
#[cfg(test)]
fn named_row(renderer: &Renderer) -> (u32, u32) {
    let row = renderer.sidebar_row_rect(1).expect("drawn");
    (
        num::u32_from_f32(row.y),
        num::u32_from_f32(row.y + row.height),
    )
}

/// The field's box (its ring, left and right) and the text cursor's
/// left edge, in pixels, as drawn for `field`, read in its row alone.
/// The cursor is told from the letters, which may share its color, by
/// its height: a column of it as tall as a line and a quarter.
#[cfg(test)]
fn ring_and_caret(renderer: &mut Renderer, field: (&str, usize)) -> ((u32, u32), u32) {
    let ui = ResolvedTheme::default().ui;
    draw(renderer, Some(field), None);
    let frame = renderer.capture().unwrap();
    let (top, foot) = named_row(renderer);
    let count = |x: u32, color| {
        let want = rgba(color);
        (top..foot)
            .filter(|y| close(frame.pixel(x, *y), want))
            .count()
    };
    let ring: Vec<u32> = (0..frame.width)
        .filter(|x| count(*x, ui.accent) > 0)
        .collect();
    let ring = (
        *ring.first().expect("the field is ringed"),
        *ring.last().unwrap(),
    );
    // 13 points, a line and a quarter tall, on a 2x screen: 32 px and
    // more; a letter is well under.
    let caret = (0..frame.width).find(|x| count(*x, ui.cursor) >= 30);
    (ring, caret.expect("a text cursor is drawn"))
}

/// The text cursor is drawn after the characters before it: at the
/// field's left with none, further right as there are more, and,
/// with more text than the field holds and the cursor at its end,
/// still inside the field. Fails on a cursor always at the end, and
/// on one pushed out of the field by a long name.
#[test]
fn the_text_cursor_is_after_the_characters_before_it() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_ui_scale(2.0);
    let ((left, right), at_start) = ring_and_caret(&mut renderer, ("api server", 0));
    // The field's padding, 9 points, and the cursor's gap, 1 point.
    assert!(
        at_start >= left && at_start <= left + 24,
        "{left} {at_start}"
    );
    let (_, inside) = ring_and_caret(&mut renderer, ("api server", 3));
    let (_, at_end) = ring_and_caret(&mut renderer, ("api server", 10));
    assert!(
        at_start < inside && inside < at_end,
        "{at_start} {inside} {at_end}"
    );
    let long = "the api server and the workers that feed it and more";
    let (_, past) = ring_and_caret(&mut renderer, (long, long.chars().count()));
    assert!(past > at_end && past < right, "{past} in {left}..{right}");
}

/// The row being named, under the pointer, shows no close button:
/// every point across it is the row. Without the field, the same row
/// has one. Fails on a close button left under the field.
#[test]
fn a_row_being_named_has_no_close_button() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_ui_scale(2.0);
    let across = |renderer: &Renderer| {
        let row = renderer.sidebar_row_rect(1).expect("drawn");
        let y = row.y + row.height * 0.5;
        (0..num::u32_from_f32(WIDTH))
            .map(|x| renderer.sidebar_hit(num::f32_from_u32(x), y))
            .collect::<Vec<_>>()
    };
    draw(&mut renderer, Some(("api", 3)), Some(1));
    assert!(
        across(&renderer)
            .iter()
            .all(|hit| *hit == SidebarHit::Row(1))
    );
    draw(&mut renderer, None, Some(1));
    assert!(
        across(&renderer).contains(&SidebarHit::Close(1)),
        "the premise"
    );
}

/// The field is drawn in its row alone: every pixel outside that row
/// is as it is with no name being typed. Fails on a field drawn
/// anywhere else, or one that moves the other rows.
#[test]
fn the_field_changes_its_row_alone() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_ui_scale(2.0);
    draw(&mut renderer, None, None);
    let plain = renderer.capture().unwrap();
    draw(&mut renderer, Some(("api server", 3)), None);
    let named = renderer.capture().unwrap();
    let (top, foot) = named_row(&renderer);
    let differs = |y: u32| (0..named.width).any(|x| named.pixel(x, y) != plain.pixel(x, y));
    let mut outside = (0..named.height).filter(|y| *y < top || *y >= foot);
    assert_eq!(
        outside.find(|y| differs(*y)),
        None,
        "a line outside row 1 changed"
    );
    assert!(
        (top..foot).any(differs),
        "the premise: the field is drawn in its row"
    );
}
