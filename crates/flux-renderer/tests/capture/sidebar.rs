//! The sidebar: its entries, status dots and bars, as a panel and as
//! a rail.

use super::pixels::{assert_pixel, bounds_of, close, has_ink, menlo, renderer, rgba};
use flux_renderer::{Frame, InputBar, NoticeTone, Renderer, SidebarList};
use flux_types::{Color, Rect, ResolvedTheme, Scene, SidebarStrip, num};

/// A change to the sidebar alone sends only the sidebar's part of the
/// draw list (a working tab's bar changes it many times a second).
/// What is painted before it stays as it was, what is painted after
/// it moves to its new place, and a longer or shorter sidebar is no
/// different.
#[test]
fn a_sidebar_change_leaves_the_rest_of_the_window_as_it_was() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let running = Color::new(0.0, 1.0, 0.0, 1.0);
    let mut ui = ResolvedTheme::default().ui;
    ui.sidebar_running = running;
    renderer.set_ui_theme(ui);
    let cell = renderer.cell_metrics();
    // Painted before the sidebar: an input bar's text. After it: a
    // notice.
    renderer.set_input_bars(&[InputBar {
        origin: [320.0, 400.0],
        width: 400.0,
        text: "MMMM".into(),
        cursor: None,
        paint: Vec::new(),
        suggestion: None,
    }]);
    renderer.set_notice_area(320.0, 400.0);
    renderer.set_notice("still here", NoticeTone::Info);
    let notice_left = renderer.notice_left().unwrap();
    let background = ResolvedTheme::default().background;
    let typed = Rect::new(
        320.0 + 2.0 * cell.width,
        400.0 + cell.height,
        4.0 * cell.width,
        cell.height,
    );
    let check = |frame: &Frame, what: &str| {
        assert!(
            has_ink(frame, typed, background),
            "{what}: the input bar's text is gone"
        );
        assert!(
            has_ink(frame, Rect::new(notice_left, 0.0, 200.0, 120.0), background),
            "{what}: the notice is gone"
        );
    };
    let frame = rows_drawn(&mut renderer, 1, None);
    check(&frame, "one entry");
    assert_eq!(bounds_of(&frame, running), None);
    let frame = rows_drawn(&mut renderer, 4, Some(flux_renderer::Sweep::Filled(0.5)));
    check(&frame, "four entries with bars");
    let (_, top, _, bottom) = bounds_of(&frame, running).expect("bars");
    assert!(bottom - top > 100, "four bars, one under another");
    let frame = rows_drawn(&mut renderer, 1, Some(flux_renderer::Sweep::Sliding(0.5)));
    check(&frame, "back to one");
    let (_, top, _, bottom) = bounds_of(&frame, running).expect("a bar");
    assert!(bottom - top < 20, "one bar: nothing left over from four");
}

/// A working entry's bar: filled as far as the program says, or a
/// comet whose head is further along the later it is in its crossing.
#[test]
fn a_working_entry_draws_its_bar() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let running = Color::new(0.0, 1.0, 0.0, 1.0);
    let mut ui = ResolvedTheme::default().ui;
    ui.sidebar_running = running;
    renderer.set_ui_theme(ui);
    let mut right_end = |sweep| {
        let mut entry = tab("build", flux_renderer::TabStatus::Idle);
        entry.sweep = sweep;
        show(
            &mut renderer,
            &SidebarList::of_tabs(vec![entry]),
            0,
            None,
            full(300.0),
        );
        let frame = renderer.capture().unwrap();
        bounds_of(&frame, running).map(|(_, _, right, _)| right)
    };
    assert_eq!(right_end(None), None, "no bar on an idle entry");
    let third = right_end(Some(flux_renderer::Sweep::Filled(0.33))).expect("a bar");
    let most = right_end(Some(flux_renderer::Sweep::Filled(0.9))).expect("a bar");
    assert!(most > third + 100, "filled further: {third} then {most}");

    let early = right_end(Some(flux_renderer::Sweep::Sliding(0.35))).expect("a comet");
    let late = right_end(Some(flux_renderer::Sweep::Sliding(0.65))).expect("a comet");
    assert!(late > early + 40, "its head moves on: {early} then {late}");
}

pub(super) fn tab(title: &str, status: flux_renderer::TabStatus) -> flux_renderer::SidebarEntry {
    flux_renderer::SidebarEntry {
        title: title.into(),
        subtitle: "main".into(),
        status,
        icon: flux_renderer::Icon::SquareTerminal,
        hint: "⌘1".into(),
        sweep: None,
    }
}

/// Draw `count` idle rows titled "build", each with `sweep`, and
/// take the picture.
#[cfg(test)]
fn rows_drawn(renderer: &mut Renderer, count: usize, sweep: Option<flux_renderer::Sweep>) -> Frame {
    let list: Vec<_> = (0..count)
        .map(|_| {
            let mut entry = tab("build", flux_renderer::TabStatus::Idle);
            entry.sweep = sweep;
            entry
        })
        .collect();
    show(renderer, &SidebarList::of_tabs(list), 0, None, full(300.0));
    renderer.capture().unwrap()
}

/// Draw `list` as the scene's sidebar. No footer comes with it.
pub(super) fn show(
    renderer: &mut Renderer,
    list: &SidebarList,
    focused: usize,
    hovered: Option<usize>,
    look: flux_renderer::SidebarLook,
) {
    renderer.draw(&Scene {
        sidebar: Some(SidebarStrip {
            list: list.clone(),
            focused,
            hovered,
            look,
        }),
        ..Scene::default()
    });
}

/// The full panel, `width` pixels wide, from the window's top.
pub(super) const fn full(width: f32) -> flux_renderer::SidebarLook {
    flux_renderer::SidebarLook {
        width,
        top: 0.0,
        labels: 1.0,
        floating: false,
        plus_lit: false,
    }
}

/// The focused sidebar entry is a rounded highlight set in from the
/// panel's edges, not a bar across it.
#[test]
fn the_focused_sidebar_entry_is_an_inset_rounded_highlight() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    renderer.set_ui_scale(2.0);
    let entries = SidebarList::of_tabs(vec![tab("flux", flux_renderer::TabStatus::Idle)]);
    show(&mut renderer, &entries, 0, None, full(400.0));
    let frame = renderer.capture().unwrap();

    let (x0, y0, x1, y1) = bounds_of(&frame, ui.tab_focused_bg).expect("a highlight is drawn");
    assert!(
        x0 >= 10 && x1 <= 390,
        "the highlight spans {x0}..{x1} of a 400px panel"
    );
    assert!(y1 - y0 > 70, "the highlight is {}px tall", y1 - y0);
    // Its corner pixel is the panel showing through.
    assert_pixel(
        &frame,
        num::f32_from_u32(x0),
        num::f32_from_u32(y0),
        ui.tab_bg,
        "highlight corner",
    );
    assert_pixel(
        &frame,
        2.0,
        num::f32_from_u32(u32::midpoint(y0, y1)),
        ui.tab_bg,
        "panel edge",
    );
}

/// Status dots are drawn shapes: a filled disc for running, a ring
/// for waiting, nothing for idle.
#[test]
fn sidebar_status_dots_are_discs_and_rings() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    renderer.set_ui_scale(2.0);
    // Focus an entry that is not shown, so nothing else is in play.
    let dot = |renderer: &mut Renderer, status| {
        show(
            renderer,
            &SidebarList::of_tabs(vec![tab("x", status)]),
            9,
            None,
            full(400.0),
        );
        let frame = renderer.capture().unwrap();
        bounds_of(&frame, ui.sidebar_running).map(|(x0, y0, x1, y1)| {
            let center = frame.pixel(u32::midpoint(x0, x1), u32::midpoint(y0, y1));
            (
                x1 - x0 + 1,
                y1 - y0 + 1,
                close(center, rgba(ui.sidebar_running)),
            )
        })
    };
    assert_eq!(dot(&mut renderer, flux_renderer::TabStatus::Idle), None);
    let (w, h, filled) = dot(&mut renderer, flux_renderer::TabStatus::Running).unwrap();
    assert!(
        (13..=17).contains(&w) && (13..=17).contains(&h),
        "a {w}x{h} dot"
    );
    assert!(filled, "a running dot is filled");
    let (w, h, filled) = dot(&mut renderer, flux_renderer::TabStatus::Waiting).unwrap();
    assert!(
        (13..=17).contains(&w) && (13..=17).contains(&h),
        "a {w}x{h} ring"
    );
    assert!(!filled, "a waiting dot is a ring");
}

/// The sidebar is sized in points: everything doubles on a 2x screen,
/// the rows and the close button the pointer finds on them alike.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "doubling the scale doubles each size exactly; that is the claim under test"
)]
fn sidebar_entries_grow_with_the_screen_scale() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    renderer.set_ui_scale(1.0);
    let (row1, button1) = hovered_row(&mut renderer, 200.0);
    renderer.set_ui_scale(2.0);
    let (row2, button2) = hovered_row(&mut renderer, 400.0);
    let (row1, row2) = (row1.unwrap(), row2.unwrap());
    assert_eq!(row2.height, row1.height * 2.0);
    assert_eq!(row2.y, row1.y * 2.0, "the space above the first row");
    assert!(!button1.is_empty(), "a close button");
    assert_eq!(button2.len(), button1.len() * 2, "the button's width");
    assert_eq!(button2[0], button1[0] * 2, "its left edge");
}

/// One entry, hovered, in a panel `width` pixels wide: where its row
/// is drawn, and each pixel across the row's middle that is its close
/// button.
fn hovered_row(renderer: &mut Renderer, width: f32) -> (Option<Rect>, Vec<u32>) {
    let entries = SidebarList::of_tabs(vec![tab("flux", flux_renderer::TabStatus::Idle)]);
    show(renderer, &entries, 9, Some(0), full(width));
    let Some(row) = renderer.sidebar_row_rect(0) else {
        return (None, Vec::new());
    };
    let y = row.y + row.height * 0.5;
    let button = (0..num::u32_from_f32(width))
        .filter(|x| {
            renderer.sidebar_hit(num::f32_from_u32(*x), y) == flux_renderer::SidebarHit::Close(0)
        })
        .collect();
    (Some(row), button)
}

/// As a rail the panel shows each tab's icon and status dot and none
/// of its words; opened, the same entries show their words too, and
/// the panel casts a shadow on what it now lies over.
#[test]
fn the_sidebar_rail_shows_icons_and_opens_to_show_words() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let ui = ResolvedTheme::default().ui;
    renderer.set_ui_scale(2.0);
    let rail = renderer.sidebar_rail_width();
    assert!((80.0..=110.0).contains(&rail), "a rail {rail}px wide at 2x");
    let entries = SidebarList::of_tabs(vec![
        tab("flux", flux_renderer::TabStatus::Running),
        tab("notes", flux_renderer::TabStatus::Idle),
    ]);
    let look = |width: f32, labels: f32, floating: bool| flux_renderer::SidebarLook {
        width,
        top: 0.0,
        labels,
        floating,
        plus_lit: false,
    };

    // Closed: nothing is drawn right of the rail, and the dot is on.
    show(&mut renderer, &entries, 9, None, look(rail, 0.0, false));
    let frame = renderer.capture().unwrap();
    let theme = ResolvedTheme::default();
    assert_pixel(
        &frame,
        rail + 30.0,
        60.0,
        theme.background,
        "beside the rail",
    );
    let (ix0, _, ix1, _) = bounds_of(&frame, ui.tab_text).expect("the tabs' icons");
    assert!(
        ix1 < num::u32_from_f32(rail),
        "ink at {ix0}..{ix1}: only icons, inside the rail"
    );
    assert!(
        bounds_of(&frame, ui.sidebar_running).is_some(),
        "the status dot"
    );

    // Open over the panes: words reach well past the rail, and a
    // shadow falls just outside the panel's edge.
    show(&mut renderer, &entries, 9, None, look(460.0, 1.0, true));
    let frame = renderer.capture().unwrap();
    let (_, _, wx1, _) = bounds_of(&frame, ui.tab_text).expect("icons and titles");
    assert!(
        wx1 > num::u32_from_f32(rail) + 40,
        "titles are drawn out to {wx1}"
    );
    let light = |p: [u8; 4]| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]);
    assert!(
        light(frame.pixel(466, 300)) + 6 < light(rgba(theme.background)),
        "no shadow beside the open rail"
    );
    assert_pixel(&frame, 700.0, 300.0, theme.background, "far from the panel");

    // Half open: the words are there but faint, not at full strength.
    show(&mut renderer, &entries, 9, None, look(300.0, 0.5, true));
    let frame = renderer.capture().unwrap();
    let full_ink = (num::u32_from_f32(rail) + 10..290)
        .any(|x| (0..200).any(|y| close(frame.pixel(x, y), rgba(ui.tab_text))));
    assert!(!full_ink, "half-shown words are drawn at full strength");
}

/// The same panel sends nothing again.
///
/// A hover, the scale, the window's height or stale glyphs send it
/// once more, and taking it down sends once.
#[test]
fn the_same_panel_is_sent_once() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let list = SidebarList::of_tabs(vec![tab("flux", flux_renderer::TabStatus::Idle)]);
    let look = full(300.0);
    show(&mut renderer, &list, 0, None, look);
    let once = renderer.sidebar_sent();
    show(&mut renderer, &list, 0, None, look);
    assert_eq!(renderer.sidebar_sent(), once, "as it was");
    show(&mut renderer, &list, 0, Some(0), look);
    assert_eq!(renderer.sidebar_sent(), once + 1, "a hover");
    show(&mut renderer, &list, 0, Some(0), look);
    assert_eq!(renderer.sidebar_sent(), once + 1, "the same hover");
    renderer.set_ui_scale(2.0);
    show(&mut renderer, &list, 0, Some(0), look);
    assert_eq!(renderer.sidebar_sent(), once + 2, "a scale");
    renderer.resize(800, 900);
    show(&mut renderer, &list, 0, Some(0), look);
    assert_eq!(renderer.sidebar_sent(), once + 3, "a taller window");
    renderer.rebuild_font(menlo(20.0)).unwrap();
    show(&mut renderer, &list, 0, Some(0), look);
    assert_eq!(renderer.sidebar_sent(), once + 4, "glyphs gone stale");
    renderer.draw(&Scene::default());
    assert_eq!(renderer.sidebar_sent(), once + 5, "taken down");
    renderer.draw(&Scene::default());
    assert_eq!(renderer.sidebar_sent(), once + 5, "none for none");
}
