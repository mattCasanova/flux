use std::path::PathBuf;

use flux_config::rows::{FONT_SIZE, UI_FONT_SIZE};
use flux_config::{Config, Ui, UiWeight};
use flux_drawlist::DrawList;
use flux_engine::{FaceNamed, News, SettingsRead, WindowShape};
use flux_font::Weight;
use flux_input::{Dropped, Input, Modifiers, PointerShape};
use flux_keys::Action;
use flux_math::{PixelSize, Point, Rect, Size};
use flux_mux::PaneId;
use flux_testscene::{HalfItsSize, TERMINAL_FONT, default_theme};
use flux_window::App as _;

use crate::drive::{WINDOW, chord_of, every_pane, key_of, noting};
use crate::engine::{LEFT_PRESS, LEFT_RELEASE, Running, SIZE, running_on};
use crate::fakes::{Asked, ShellsRecord};
use crate::live::at_the_start;

// The settings file read, with Flux's own text as said and nothing else
// new. 19.5 points is one and a half times the 13 all is laid out at.
fn interface(font_size: f32, family: &str) -> News {
    weighing(font_size, family, UiWeight::Normal)
}

fn weighing(font_size: f32, family: &str, font_weight: UiWeight) -> News {
    News::Settings(SettingsRead::Taken {
        live: at_the_start(),
        theme: Box::new(default_theme()),
        theme_named: None,
        problems: Vec::new(),
        face: FaceNamed {
            interface: Ui {
                font_size,
                font_family: family.to_owned(),
                font_weight,
                all_fonts: false,
            },
            ..FaceNamed::of(&Config::default())
        },
    })
}

// A window of 1000 by 600 with a sidebar of 230 and no padding, and a
// cell of 8 by 16: 96 columns in the 770 beside the sidebar.
fn started() -> (Running, std::rc::Rc<ShellsRecord>, PaneId) {
    let window = WindowShape {
        size: SIZE,
        ..WINDOW
    };
    let (router, shells) = noting(window, Config::default().sidebar, &HalfItsSize);
    let pane = every_pane(&router)[0];
    (running_on(router), shells, pane)
}

fn hears(running: &mut Running, news: News) {
    running.messenger.tell(news);
    running.engine.woken();
}

// The frame the engine draws now.
fn frame(running: &mut Running) -> DrawList {
    let _before = running.asked();
    running.engine.draw();
    running
        .asked()
        .into_iter()
        .find_map(|asked| match asked {
            Asked::Draw { list, .. } => Some(list),
            Asked::Resize(_)
            | Asked::EndResize
            | Asked::SetScale(_)
            | Asked::SetTerminalFace(_)
            | Asked::SetInterfaceFamily(_)
            | Asked::SetInterfaceWeight(_) => None,
        })
        .unwrap_or_else(|| panic!("no frame was drawn"))
}

// Laid out at one size and drawn at another: a hair off, and no more.
fn near(one: Rect, other: Rect) -> bool {
    let close = |a: f32, b: f32| (a - b).abs() < 0.01;
    close(one.origin.x, other.origin.x)
        && close(one.origin.y, other.origin.y)
        && close(one.size.width, other.size.width)
        && close(one.size.height, other.size.height)
}

fn has_a_rect(list: &DrawList, wanted: Rect) -> bool {
    list.rects().any(|(rect, _)| near(rect, wanted))
}

fn click_on(running: &mut Running, words: &str) {
    let list = frame(running);
    let found = list.texts().find(|text| text.content == words);
    let origin = found.map_or_else(
        || panic!("nothing drawn says {words:?}"),
        |text| text.origin,
    );
    let at = Point::new(origin.x + 2.0, origin.y + 2.0);
    running.engine.input(Input::PointerMoved(at));
    running.engine.input(LEFT_PRESS);
    running.engine.input(LEFT_RELEASE);
}

fn open_the_page(running: &mut Running) {
    let chord = chord_of(Action::OpenSettings);
    running.engine.input(Input::Modifiers(chord.modifiers));
    running.engine.input(key_of(chord));
    running.engine.input(Input::Modifiers(Modifiers::default()));
}

#[test]
fn at_a_zoom_of_one_the_frame_is_the_routers_own() {
    let (mut running, _shells, _pane) = started();
    let list = frame(&mut running);
    assert!(has_a_rect(&list, Rect::new(0.0, 0.0, 1000.0, 34.0)));
    assert!(has_a_rect(&list, Rect::new(0.0, 34.0, 230.0, 566.0)));
    hears(&mut running, interface(13.0, ""));
    assert_eq!(frame(&mut running), list, "13 points is what it has");
}

// The old Flux's: everything Flux shows grows with its text, but the
// title bar, which holds the window's own buttons, and the terminal's
// text, which has a size of its own.
#[test]
fn larger_text_of_fluxs_own_draws_all_but_the_title_bar_and_the_terminals_text_larger() {
    let (mut running, shells, pane) = started();
    let told = || shells.told_last(pane).map(|size| size.grid);
    let before = told().unwrap_or_else(|| panic!("the shell was told no size"));
    assert_eq!(before.columns, 96);
    let redraws = running.window.redraws_asked.get();

    hears(&mut running, interface(19.5, ""));
    assert!(running.window.redraws_asked.get() > redraws);
    let list = frame(&mut running);
    assert!(
        has_a_rect(&list, Rect::new(0.0, 0.0, 1000.0, 34.0)),
        "the title bar is as it was"
    );
    assert!(
        has_a_rect(&list, Rect::new(0.0, 34.0, 345.0, 566.0)),
        "the sidebar is half as wide again, and starts under the bar"
    );
    let search = list.texts().find(|text| text.content == "Search tabs...");
    let size = search.map(|text| text.font.size);
    assert!(
        size.is_some_and(|size| (size - 19.5).abs() < 0.001),
        "{size:?}"
    );
    let grids: Vec<_> = list.cell_grids().collect();
    assert!(!grids.is_empty(), "the pane's box is cells");
    for grid in grids {
        assert!((grid.size - TERMINAL_FONT.size).abs() < f32::EPSILON);
        assert!(grid.origin.x >= 344.99, "{:?}", grid.origin);
    }
    // 655 points beside the sidebar, in cells that are still 8 wide.
    let after = told().unwrap_or_else(|| panic!("the shell was told no size"));
    assert_eq!((after.columns, after.rows), (81, before.rows));

    hears(&mut running, interface(13.0, ""));
    assert_eq!(told(), Some(before), "and back");
}

#[test]
fn a_press_lands_on_what_is_drawn_under_it_at_any_zoom() {
    let (mut running, _shells, _pane) = started();
    hears(&mut running, interface(19.5, ""));
    open_the_page(&mut running);
    click_on(&mut running, "+");
    assert_eq!(*running.widths_saved.borrow(), [FONT_SIZE.set_to(15.0)]);
    click_on(&mut running, "Interface");
    click_on(&mut running, "−");
    assert_eq!(
        *running.widths_saved.borrow(),
        [FONT_SIZE.set_to(15.0), UI_FONT_SIZE.set_to(18.5)]
    );
    let list = frame(&mut running);
    let shown = list.texts().any(|text| text.content == "18.5");
    assert!(shown, "the row says what the window has");
    let sidebar = Rect::new(0.0, 34.0, 230.0 * 18.5 / 13.0, 566.0);
    assert!(has_a_rect(&list, sidebar), "and the window has it at once");
}

// The window says a drop's place in its own points, as it says a press's.
// At one and a half the room is 667 of Flux's points wide and the gap of a
// split near 451: 600 of the window's is 400 of Flux's, in the left pane,
// and 600 of Flux's would be in the right.
#[test]
fn a_file_dropped_lands_on_the_pane_drawn_under_it_at_any_zoom() {
    let (mut running, shells, left) = started();
    hears(&mut running, interface(19.5, ""));
    let chord = chord_of(Action::SplitRight);
    running.engine.input(Input::Modifiers(chord.modifiers));
    running.engine.input(key_of(chord));
    running.engine.input(Input::Modifiers(Modifiers::default()));
    assert_eq!(shells.alive().len(), 2, "the pane was split");
    let _the_split = shells.sent();
    running.engine.input(Input::Dropped(Dropped {
        file: PathBuf::from("/tmp/one"),
        at: Some(Point::new(600.0, 300.0)),
    }));
    assert_eq!(shells.sent(), [(left, b"/tmp/one ".to_vec())]);
}

#[test]
fn a_window_of_another_size_is_laid_out_at_the_zoom_there_is() {
    let (mut running, shells, pane) = started();
    hears(&mut running, interface(19.5, ""));
    running.window.size.set(Size::new(1300.0, 600.0));
    running.engine.resized(PixelSize {
        width: 1300,
        height: 600,
    });
    // 955 points beside a sidebar of 345.
    let columns = shells.told_last(pane).map(|size| size.grid.columns);
    assert_eq!(columns, Some(119));
    let list = frame(&mut running);
    assert!(has_a_rect(&list, Rect::new(0.0, 0.0, 1300.0, 34.0)));
}

// The pointer has not moved, and the sidebar's edge has come under it.
#[test]
fn the_pointer_is_on_what_a_new_zoom_brings_under_it() {
    let (mut running, _shells, _pane) = started();
    running
        .engine
        .input(Input::PointerMoved(Point::new(346.0, 300.0)));
    assert_eq!(*running.window.pointers_shown.borrow(), []);
    hears(&mut running, interface(19.5, ""));
    assert_eq!(
        *running.window.pointers_shown.borrow(),
        [PointerShape::SplitAcross]
    );
}

// The window is told in its own points. The search field's caret is at
// 63, 9 under the title bar, 1.5 by 16: half as far again from the left
// and from the bar, which is still 34 tall, and half as large again.
#[test]
fn the_carets_area_is_told_in_the_windows_points() {
    let (mut running, _shells, _pane) = started();
    hears(&mut running, interface(19.5, ""));
    click_on(&mut running, "Search tabs...");
    let areas = running.window.caret_areas.borrow().clone();
    let Some(area) = areas.last() else {
        panic!("no caret's area was told");
    };
    assert!(near(*area, Rect::new(94.5, 47.5, 2.25, 24.0)), "{area:?}");
}

#[test]
fn a_family_named_for_fluxs_own_text_is_the_renderers_told_once() {
    let (mut running, _shells, _pane) = started();
    let families = |of: &Running| -> Vec<String> {
        of.asked()
            .into_iter()
            .filter_map(|asked| match asked {
                Asked::SetInterfaceFamily(family) => Some(family),
                Asked::SetInterfaceWeight(_)
                | Asked::Resize(_)
                | Asked::EndResize
                | Asked::SetScale(_)
                | Asked::SetTerminalFace(_)
                | Asked::Draw { .. } => None,
            })
            .collect()
    };
    let redraws = running.window.redraws_asked.get();
    hears(&mut running, interface(13.0, "Helvetica"));
    assert_eq!(families(&running), ["Helvetica"]);
    assert!(running.window.redraws_asked.get() > redraws);
    hears(&mut running, interface(13.0, "Helvetica"));
    assert_eq!(families(&running), Vec::<String>::new(), "it has it");
    hears(&mut running, interface(13.0, ""));
    assert_eq!(families(&running), [""], "the system's own again");
}

// Its own setting, apart from the terminal's: the renderer is told how
// heavy Flux's own words are once, and the window is drawn again, as the
// words are another width.
#[test]
fn how_heavy_fluxs_own_text_is_is_the_renderers_told_once() {
    let (mut running, _shells, _pane) = started();
    let weights = |of: &Running| -> Vec<Weight> {
        of.asked()
            .into_iter()
            .filter_map(|asked| match asked {
                Asked::SetInterfaceWeight(weight) => Some(weight),
                Asked::SetInterfaceFamily(_)
                | Asked::Resize(_)
                | Asked::EndResize
                | Asked::SetScale(_)
                | Asked::SetTerminalFace(_)
                | Asked::Draw { .. } => None,
            })
            .collect()
    };
    let redraws = running.window.redraws_asked.get();
    hears(&mut running, weighing(13.0, "", UiWeight::Semibold));
    assert_eq!(weights(&running), [Weight::Semibold]);
    assert!(running.window.redraws_asked.get() > redraws);
    hears(&mut running, weighing(13.0, "", UiWeight::Semibold));
    assert_eq!(weights(&running), Vec::<Weight>::new(), "it has it");
    hears(&mut running, weighing(13.0, "", UiWeight::Bold));
    assert_eq!(weights(&running), [Weight::Bold]);
    hears(&mut running, weighing(13.0, "", UiWeight::Normal));
    assert_eq!(weights(&running), [Weight::Regular]);
}
