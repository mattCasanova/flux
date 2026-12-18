//! The footer strip: it keeps to its rect at every width and answers
//! for a chip wherever one is drawn; set as it was it sends nothing;
//! and `None` leaves the frame as if it had never been given.

use super::changes_room::{backdrop, outside_changed, pixel, pixels_in};
use super::pixels::{menlo, renderer, renderer_at};
use flux_renderer::{Chip, ChipKind, FooterLook, FooterView, Frame, Renderer};
use flux_types::{FooterStrip, Rect, Scene, num};

/// The chips' colors (`crate::looks::FOOTER`).
const fn look() -> FooterLook {
    crate::looks::FOOTER
}

/// A folder, a branch and changes, the first two too long for most
/// strips, each `hovered` or not.
fn view(hovered: bool) -> FooterView {
    let chips = [
        (
            ChipKind::Folder,
            "~/src/far/down/a/folder/of/many/names/flux",
        ),
        (ChipKind::Branch, "feat/a-branch-with-a-very-long-name"),
        (ChipKind::Changes, "3 · +120 \u{2212}14"),
    ]
    .map(|(kind, text)| Chip {
        kind,
        text: text.into(),
        hovered,
    });
    FooterView {
        chips: chips.to_vec(),
    }
}

/// The strip in `rect` showing `view`, and the frame.
#[cfg(test)]
fn shown(renderer: &mut Renderer, view: &FooterView, rect: Rect) -> Frame {
    renderer.draw(&strip(Some(view), rect, look()));
    renderer.capture().unwrap()
}

/// The scene whose strip is `view` at `at` in `look`, or none.
fn strip(view: Option<&FooterView>, at: Rect, look: FooterLook) -> Scene {
    Scene {
        footer: view.map(|view| FooterStrip {
            view: view.clone(),
            at,
            look,
        }),
        ..Scene::default()
    }
}

/// Inside `rect`, a pixel where `frame` differs from `strip` (the
/// strip with no chips) that answers for no chip: how many, and the
/// first.
fn drawn_unanswered(
    renderer: &Renderer,
    frame: &Frame,
    strip: &Frame,
    rect: Rect,
) -> (usize, Option<(u32, u32)>) {
    let mut found = (0, None);
    for (x, y) in pixels_in(rect) {
        let at = (num::f32_from_u32(x) + 0.5, num::f32_from_u32(y) + 0.5);
        if pixel(frame, x, y) != pixel(strip, x, y) && renderer.footer_hit(at.0, at.1).is_none() {
            found.0 += 1;
            found.1 = found.1.or(Some((x, y)));
        }
    }
    found
}

/// From no width to 60 cells, a cell at a time, on screens of three
/// scales, every chip hovered so its box is marked: nothing is drawn
/// outside the rect, and inside it every pixel a chip drew answers for
/// a chip. With no width, nothing is drawn and nothing answers.
#[test]
fn a_footer_keeps_to_its_rect_at_every_width() {
    for scale in [1.0, 1.25, 2.0] {
        let Some(mut renderer) = renderer_at(menlo(20.0), scale) else {
            return;
        };
        backdrop(&mut renderer);
        let bare = renderer.capture().unwrap();
        let (cell, height) = (renderer.cell_metrics().width, renderer.footer_height());
        for cells in 0..=60u16 {
            let rect = Rect::new(100.0, 300.0, f32::from(cells) * cell, height);
            let what = format!("{scale}x, {cells} cells");
            let strip = shown(&mut renderer, &FooterView::default(), rect);
            let frame = shown(&mut renderer, &view(true), rect);
            let (count, first) = outside_changed(&frame, &bare, rect);
            assert_eq!(
                count, 0,
                "{what}: {count} rows changed outside the rect, the first {first:?}"
            );
            let (count, first) = drawn_unanswered(&renderer, &frame, &strip, rect);
            assert_eq!(
                count, 0,
                "{what}: {count} pixels drawn answer no chip, the first {first:?}"
            );
            if cells == 0 {
                assert!(frame.rgba == bare.rgba, "no width draws nothing");
                let any = (0..800)
                    .step_by(5)
                    .any(|x| renderer.footer_hit(num::f32_from_u32(x), 300.0).is_some());
                assert!(!any, "no width answers nothing");
            }
        }
    }
}

/// Set again as it was, the strip sends nothing to the GPU and leaves
/// the frame as it was; a change to a chip, the rect or the screen
/// draws it again, once.
#[test]
fn a_footer_set_as_it_was_sends_nothing() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let rect = Rect::new(0.0, 560.0, 800.0, renderer.footer_height());
    let frame = shown(&mut renderer, &view(false), rect);
    let mut sent = renderer.footer_sent();
    let mut again = |renderer: &mut Renderer, view: Option<&FooterView>, rect: Rect| {
        renderer.draw(&strip(view, rect, look()));
        let now = renderer.footer_sent();
        std::mem::replace(&mut sent, now) != now
    };
    assert!(!again(&mut renderer, Some(&view(false)), rect), "as it was");
    assert!(
        renderer.capture().unwrap().rgba == frame.rgba,
        "the frame too"
    );
    let mut renamed = view(false);
    renamed.chips[1].text = "main".into();
    let narrower = Rect {
        width: 700.0,
        ..rect
    };
    for (what, view, at) in [
        ("a hover", view(true), rect),
        ("a chip's words", renamed, rect),
        ("a rect", view(false), narrower),
    ] {
        assert!(again(&mut renderer, Some(&view), at), "{what}");
        assert!(
            !again(&mut renderer, Some(&view), at),
            "{what}, then as it was"
        );
    }
    renderer.set_ui_scale(2.0);
    assert!(
        again(&mut renderer, Some(&view(false)), narrower),
        "a scale"
    );
    renderer.rebuild_font(menlo(18.0)).unwrap();
    assert!(
        again(&mut renderer, Some(&view(false)), narrower),
        "glyphs gone stale"
    );
    assert!(again(&mut renderer, None, narrower), "taken down");
    assert!(!again(&mut renderer, None, narrower), "none for none");
    renderer.draw(&strip(Some(&view(false)), narrower, look()));
    let before = renderer.footer_sent();
    let mut green = look();
    green.folder = green.added;
    renderer.draw(&strip(Some(&view(false)), narrower, green));
    assert_eq!(renderer.footer_sent(), before + 1, "a look");
}

/// A strip taken down with `None` leaves the frame as one never given
/// a strip, and answers for no chip where its chips were.
#[test]
fn none_takes_the_footer_down() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    backdrop(&mut renderer);
    let never = renderer.capture().unwrap();
    let rect = Rect::new(0.0, 560.0, 800.0, renderer.footer_height());
    let frame = shown(&mut renderer, &view(true), rect);
    assert!(frame.rgba != never.rgba, "the strip is drawn");
    let middle = rect.y + rect.height / 2.0;
    let chip_at = (0..800)
        .map(num::f32_from_u32)
        .find(|x| renderer.footer_hit(*x, middle).is_some())
        .unwrap();
    renderer.draw(&Scene::default());
    assert!(
        renderer.capture().unwrap().rgba == never.rgba,
        "as if never given"
    );
    assert_eq!(
        renderer.footer_hit(chip_at, middle),
        None,
        "no chip answers"
    );
}
