//! Scenes of pane frames: dividers and the focused pane's border.

use crate::stage::{Camera, Stage};
use flux_types::Rect;

/// The room the panes share and the space it sits in (under the
/// titlebar, the window's padding inside it), and the gap between
/// two panes.
fn pane_room(stage: Stage) -> (Rect, Rect, f32) {
    let (width, height) = stage.window();
    let pad = stage.px(8.0);
    let room = Rect::new(
        pad,
        stage.top() + pad,
        width - pad * 2.0,
        height - stage.top() - pad * 2.0,
    );
    let outer = Rect::new(0.0, stage.top(), width, height - stage.top());
    (room, outer, stage.px(9.0))
}

/// Three panes side by side, and the two gutters between them.
fn three_panes(stage: Stage) -> ([Rect; 3], [Rect; 2]) {
    let (room, _, gap) = pane_room(stage);
    let third = ((room.width - gap * 2.0) / 3.0).floor();
    let pane = |x: f32, width: f32| Rect::new(x, room.y, width, room.height);
    let panes = [
        pane(room.x, third),
        pane(room.x + third + gap, third),
        pane(
            room.x + third * 2.0 + gap * 2.0,
            room.width - third * 2.0 - gap * 2.0,
        ),
    ];
    let gutters = [
        pane(room.x + third, gap),
        pane(room.x + third * 2.0 + gap, gap),
    ];
    (panes, gutters)
}

/// Four panes, two over two, and their gutters: one down the whole
/// room, and one across each half.
fn four_panes(stage: Stage) -> ([Rect; 4], [Rect; 3]) {
    let (room, _, gap) = pane_room(stage);
    let half_w = ((room.width - gap) * 0.5).floor();
    let half_h = ((room.height - gap) * 0.5).floor();
    let right_x = room.x + half_w + gap;
    let right_w = room.width - half_w - gap;
    let low_y = room.y + half_h + gap;
    let low_h = room.height - half_h - gap;
    let panes = [
        Rect::new(room.x, room.y, half_w, half_h),
        Rect::new(right_x, room.y, right_w, half_h),
        Rect::new(room.x, low_y, half_w, low_h),
        Rect::new(right_x, low_y, right_w, low_h),
    ];
    let gutters = [
        Rect::new(room.x + half_w, room.y, gap, room.height),
        Rect::new(room.x, room.y + half_h, half_w, gap),
        Rect::new(right_x, room.y + half_h, right_w, gap),
    ];
    (panes, gutters)
}

/// Three panes with each in focus, and none: a pane with another
/// on both sides has no side on the room's edge but top and bottom.
pub(crate) fn frame_scenes(camera: &mut Camera) {
    for (name, focus) in [
        ("frames-3-focus-left", Some(0)),
        ("frames-3-focus-middle", Some(1)),
        ("frames-3-focus-right", Some(2)),
        ("frames-3-no-focus", None),
    ] {
        camera.shot(name, |renderer, stage| {
            let (room, outer, _) = pane_room(stage);
            let (panes, gutters) = three_panes(stage);
            let focused = focus.map(|at: usize| panes[at]);
            renderer.set_pane_frames(&gutters, focused, room, outer);
        });
    }
    camera.shot("frames-uneven-gutters", |renderer, stage| {
        let (room, outer, _) = pane_room(stage);
        let (panes, gutters) = three_panes(stage);
        let thin = Rect::new(gutters[0].x, gutters[0].y, 4.0, gutters[0].height);
        renderer.set_pane_frames(&[thin, gutters[1]], Some(panes[1]), room, outer);
    });
}

/// A grid of four panes with each in focus: gutters that end at
/// other gutters. The last also with a gutter that lies across
/// first in the list: the first gutter decides the gap the border
/// uses.
pub(crate) fn four_pane_scenes(camera: &mut Camera) {
    for (name, focus, across_first) in [
        ("frames-4-focus-top-left", 0, false),
        ("frames-4-focus-top-right", 1, false),
        ("frames-4-focus-bottom-left", 2, false),
        ("frames-4-focus-bottom-right", 3, false),
        ("frames-4-gutter-across-first", 3, true),
    ] {
        camera.shot(name, |renderer, stage| {
            let (room, outer, _) = pane_room(stage);
            let (panes, mut gutters) = four_panes(stage);
            if across_first {
                gutters.swap(0, 1);
            }
            renderer.set_pane_frames(&gutters, Some(panes[focus]), room, outer);
        });
    }
}
