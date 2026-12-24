use flux_drawlist::{CellGrid, DrawList, Fill, Icon, Text};
use flux_font::Font;
use flux_math::num::f32_from_u32;
use flux_math::{PixelSize, Point, Rect, Scale};

use crate::helpers::{
    BLACK, MENLO_FONT, RED, RED_INK, WHITE, capture, capture_at, full_row, grid, is_inked, word,
};

// What `draw` adds, drawn inside `clip` (left, top, right and
// bottom: at a scale of 1 its points are the frame's pixels),
// against the same with no clip: every pixel inside the clip is
// as it was, and every pixel outside is the background's. So that
// this shows something, the unclipped picture has ink one pixel
// outside the clip on each of its four sides, and one pixel
// inside.
fn assert_cut_to(clip: [u32; 4], size: PixelSize, draw: fn(&mut DrawList)) {
    let [left, top, right, bottom] = clip;
    let rect = Rect::new(
        f32_from_u32(left),
        f32_from_u32(top),
        f32_from_u32(right - left),
        f32_from_u32(bottom - top),
    );
    let mut whole = DrawList::new();
    draw(&mut whole);
    let mut clipped = DrawList::new();
    clipped.clip(rect, draw);
    let (Some(whole), Some(clipped)) = (
        capture_at(Scale(1.0), size, &whole),
        capture_at(Scale(1.0), size, &clipped),
    ) else {
        return;
    };
    for (side, outside, inside) in [
        ("left", (left - 1, top), (left, top)),
        ("above", (left, top - 1), (left, top)),
        ("right", (right, top), (right - 1, top)),
        ("below", (left, bottom), (left, bottom - 1)),
    ] {
        let line = |(x, y): (u32, u32)| {
            if side == "left" || side == "right" {
                is_inked(&whole, x..x + 1, top..bottom)
            } else {
                is_inked(&whole, left..right, y..y + 1)
            }
        };
        assert!(line(outside), "nothing drawn just {side} of the clip");
        assert!(line(inside), "nothing drawn just inside the clip, {side}");
    }
    for y in 0..size.height {
        for x in 0..size.width {
            let inside = (left..right).contains(&x) && (top..bottom).contains(&y);
            let expected = if inside {
                whole.pixel(x, y)
            } else {
                Some(WHITE)
            };
            assert_eq!(clipped.pixel(x, y), expected, "at {x}, {y}");
        }
    }
}

#[test]
fn a_rect_is_drawn_only_inside_its_clip() {
    let size = PixelSize {
        width: 64,
        height: 48,
    };
    assert_cut_to([10, 12, 30, 34], size, |list| {
        list.rounded(Rect::new(2.0, 2.0, 60.0, 44.0), 6.0, RED_INK);
    });
}

#[test]
fn a_line_of_text_is_drawn_only_inside_its_clip() {
    let size = PixelSize {
        width: 128,
        height: 44,
    };
    assert_cut_to([20, 14, 70, 26], size, |list| {
        list.text(Text {
            content: "████████".to_owned(),
            origin: Point::new(4.0, 4.0),
            font: Font {
                size: 24.0,
                ..MENLO_FONT
            },
            color: BLACK,
        });
    });
}

// Lucide's panel-left at 96 pixels, four a unit: a box from 12 to
// 84 with a line down it at 36, each stroke 8 pixels wide. The
// clip's edges are inside the box's left, top and bottom strokes
// and the line down.
#[test]
fn an_icon_is_drawn_only_inside_its_clip() {
    let size = PixelSize {
        width: 96,
        height: 96,
    };
    assert_cut_to([12, 12, 36, 84], size, |list| {
        list.icon(Icon::PanelLeft, Rect::new(0.0, 0.0, 96.0, 96.0), RED_INK);
    });
}

// A letter, so that a glyph is cut: a block element is rects, as a
// fill is, and has its own test (`blocks.rs`).
#[test]
fn a_grid_s_cells_and_fills_are_drawn_only_inside_its_clip() {
    let size = PixelSize {
        width: 96,
        height: 64,
    };
    assert_cut_to([10, 12, 50, 46], size, |list| {
        let rows = (0..3).map(|row| full_row(row, 'M', 10)).collect();
        list.cell_grid(CellGrid {
            fills: vec![Fill::new(1, 0..10, RED_INK), Fill::new(2, 3..12, RED_INK)],
            ..grid(Point::new(4.0, 4.0), rows)
        });
    });
}

#[test]
fn inside_two_clips_a_rect_is_drawn_only_where_they_overlap() {
    let mut list = DrawList::new();
    list.clip(Rect::new(10.0, 10.0, 30.0, 30.0), |outer| {
        outer.clip(Rect::new(30.0, 30.0, 30.0, 30.0), |inner| {
            inner.rect(Rect::new(0.0, 0.0, 64.0, 64.0), RED_INK);
        });
    });
    let Some(frame) = capture(64, 64, &list) else {
        return;
    };
    for y in 0..64 {
        for x in 0..64 {
            let in_both = (30..40).contains(&x) && (30..40).contains(&y);
            let expected = if in_both { RED } else { WHITE };
            assert_eq!(frame.pixel(x, y), Some(expected), "at {x}, {y}");
        }
    }
}

#[test]
fn a_clip_that_leaves_nothing_draws_nothing() {
    let everything = |list: &mut DrawList| {
        list.rect(Rect::new(0.0, 0.0, 64.0, 64.0), RED_INK);
        list.text(word("Flux"));
        list.icon(Icon::Plus, Rect::new(0.0, 0.0, 32.0, 32.0), RED_INK);
        list.cell_grid(CellGrid {
            fills: vec![Fill::new(0, 0..8, RED_INK)],
            ..grid(Point::new(0.0, 0.0), vec![full_row(0, 'M', 8)])
        });
    };
    let mut list = DrawList::new();
    list.clip(Rect::new(0.0, 0.0, 20.0, 20.0), |outer| {
        outer.clip(Rect::new(40.0, 40.0, 20.0, 20.0), everything);
    });
    list.clip(Rect::new(10.0, 10.0, 0.0, 40.0), everything);
    let Some(frame) = capture(64, 64, &list) else {
        return;
    };
    assert!(!is_inked(&frame, 0..64, 0..64));
}
