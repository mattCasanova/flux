// A renderer keeps what it made of each part of the last list it drew,
// and makes again only the parts that are not what they were (Matt,
// 2026-12-31). The one new way that has to be wrong is a frame that shows
// something old. So each frame one renderer draws after another is, to
// the byte, the frame a renderer new for it draws.

use flux_color::Color;
use flux_drawlist::{DrawList, Icon, Part};
use flux_font::{TerminalFace, Weight};
use flux_math::{PixelSize, Point, Rect, Scale};
use flux_renderer::{Frame, Renderer};

use crate::helpers::{BLACK, BLUE_INK, MENLO, RED_INK, grid, row_of, word};

const SIZE: PixelSize = PixelSize {
    width: 400,
    height: 200,
};
const WIDER: PixelSize = PixelSize {
    width: 460,
    height: 220,
};
const LOOSE: TerminalFace<'static> = TerminalFace {
    family: "Menlo",
    line_spacing: 1.6,
};

// What a window is drawn from, a part of it to a field.
#[derive(Clone, Copy)]
struct Window {
    output: &'static str,
    caret: bool,
    bar: f32,
    menu: bool,
}

const AT_REST: Window = Window {
    output: "cargo build",
    caret: true,
    bar: 10.0,
    menu: false,
};

impl Window {
    fn list(self) -> DrawList {
        let mut list = DrawList::new();
        list.rect(Rect::new(0.0, 0.0, 460.0, 220.0), Color::WHITE);
        list.part(Part::Output(1), |list| {
            list.clip(Rect::new(100.0, 0.0, 300.0, 150.0), |list| {
                let rows = vec![row_of(0, self.output, BLACK), row_of(1, "done", RED_INK)];
                list.cell_grid(grid(Point::new(104.0, 4.0), rows));
            });
        });
        list.part(Part::InputBox(1), |list| {
            list.cell_grid(grid(Point::new(104.0, 160.0), vec![row_of(0, "ls", BLACK)]));
            if self.caret {
                list.rect(Rect::new(124.0, 160.0, 2.0, 16.0), BLUE_INK);
            }
        });
        list.part(Part::Sidebar, |list| {
            list.rect(Rect::new(0.0, 0.0, 96.0, 220.0), BLUE_INK.with_alpha(0.1));
            list.text(word("flux"));
            list.icon(Icon::PanelLeft, Rect::new(70.0, 10.0, 16.0, 16.0), BLACK);
            list.rounded(Rect::new(8.0, 60.0, self.bar, 2.0), 1.0, RED_INK);
        });
        if self.menu {
            list.part(Part::Menu, |list| {
                list.rounded(Rect::new(60.0, 40.0, 200.0, 100.0), 6.0, RED_INK);
                list.text(word("Close tab"));
            });
        }
        list
    }
}

// What a renderer is set to, apart from the list it is handed.
#[derive(Clone, Copy)]
struct Set {
    scale: Scale,
    size: PixelSize,
    face: TerminalFace<'static>,
    weight: Weight,
}

const FIRST: Set = Set {
    scale: Scale(1.0),
    size: SIZE,
    face: MENLO,
    weight: Weight::Regular,
};

fn fresh(set: Set) -> Option<Renderer> {
    let mut renderer = flux_testgpu::or_skip(Renderer::headless(set.size, set.scale, set.face))?;
    let _wider = renderer.set_interface_weight(set.weight);
    Some(renderer)
}

fn drawn(renderer: &mut Renderer, window: Window) -> Frame {
    renderer
        .capture(Color::WHITE, &window.list())
        .expect("a capture")
}

// Each step with what it is to show changed: a step that changed nothing
// on screen would hold for a renderer that never drew again.
fn steps() -> Vec<(&'static str, Set, Window)> {
    let menu = Window {
        menu: true,
        bar: 40.0,
        ..AT_REST
    };
    let scaled = Set {
        scale: Scale(2.0),
        ..FIRST
    };
    let wider = Set {
        size: WIDER,
        ..scaled
    };
    let bold = Set {
        weight: Weight::Bold,
        ..wider
    };
    let loose = Set {
        face: LOOSE,
        ..bold
    };
    vec![
        ("the first frame", FIRST, AT_REST),
        ("nothing changed", FIRST, AT_REST),
        (
            "the bar slid",
            FIRST,
            Window {
                bar: 40.0,
                ..AT_REST
            },
        ),
        (
            "the caret blinked off",
            FIRST,
            Window {
                caret: false,
                bar: 40.0,
                ..AT_REST
            },
        ),
        ("a menu opened", FIRST, menu),
        (
            "the menu closed and a program wrote",
            FIRST,
            Window {
                output: "cargo test",
                ..AT_REST
            },
        ),
        ("another scale", scaled, AT_REST),
        ("another size", wider, AT_REST),
        ("heavier words", bold, AT_REST),
        ("another line spacing", loose, AT_REST),
        ("a menu after all that", loose, menu),
    ]
}

fn set(renderer: &mut Renderer, from: Set, to: Set) {
    if from.scale != to.scale {
        renderer.set_scale(to.scale);
    }
    if from.size != to.size {
        renderer.resize(to.size);
    }
    if from.weight != to.weight {
        let _wider = renderer.set_interface_weight(to.weight);
    }
    if from.face != to.face {
        let _changed = renderer.set_terminal_face(to.face);
    }
}

#[test]
fn each_frame_drawn_after_another_is_the_frame_a_new_renderer_draws() {
    let Some(mut kept) = fresh(FIRST) else {
        return;
    };
    let mut before = FIRST;
    let mut last: Option<Frame> = None;
    for (step, now, window) in steps() {
        set(&mut kept, before, now);
        before = now;
        let after_another = drawn(&mut kept, window);
        let Some(mut new) = fresh(now) else {
            return;
        };
        assert!(after_another == drawn(&mut new, window), "{step}");
        if step != "nothing changed" {
            assert!(last.as_ref() != Some(&after_another), "{step}: it shows");
        }
        last = Some(after_another);
    }
}

// A part named twice is a mistake in a view, and is still drawn right.
#[test]
fn two_parts_of_one_name_are_both_drawn_each_frame() {
    let twice = |second: f32| {
        let mut list = DrawList::new();
        list.part(Part::Notice, |list| {
            list.rect(Rect::new(0.0, 0.0, 20.0, 20.0), RED_INK);
        });
        list.part(Part::Notice, |list| {
            list.rect(Rect::new(second, 0.0, 20.0, 20.0), BLUE_INK);
        });
        list
    };
    let Some(mut kept) = fresh(FIRST) else {
        return;
    };
    for second in [40.0, 40.0, 80.0] {
        let after_another = kept
            .capture(Color::WHITE, &twice(second))
            .expect("a capture");
        let Some(mut new) = fresh(FIRST) else {
            return;
        };
        let alone = new
            .capture(Color::WHITE, &twice(second))
            .expect("a capture");
        assert!(after_another == alone, "the second at {second}");
    }
}
