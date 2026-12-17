//! The mouse and a name: a double-click on a row opens its field, a
//! press elsewhere keeps the name (and does nothing more: see
//! `naming_press`), and a run of clicks is counted by what was
//! pressed, so a row, a block's header and a pane's text are never
//! one double-click.

use std::time::Duration;

use flux_types::num;
use winit::keyboard::NamedKey;

use crate::keys::Action;

use super::groups::two_groups;
use super::rerun::run;
use super::rerun_ways::header_center;
use super::test_app::{PROMPT, RUNNING, TestApp, finished};

impl TestApp {
    /// Two quick clicks on sidebar row `row`, the clock stopped.
    fn double_click_row(&mut self, row: usize) {
        self.stop_clock();
        let (x, y) = self.sidebar_entry(row);
        self.click(x, y);
        self.click(x, y);
    }

    /// Two tabs at a prompt, the second on screen.
    fn two_tabs() -> Option<Self> {
        let mut t = Self::new()?;
        t.act(Action::NewTab);
        t.feed(1, PROMPT);
        Some(t)
    }

    /// A spot on the sidebar's row `row` that, with the sidebar
    /// hidden, is on a block's header (`header`) or on a row of plain
    /// text in the pane. The sidebar is shown on return.
    fn spot_on_row_and_pane(&mut self, row: usize, header: bool) -> (f64, f64) {
        let row = self.sidebar_row(row);
        self.act(Action::ToggleSidebar);
        let (x, _) = self.in_pane();
        let x = x.min(f64::from(row.width) * 0.3);
        let band = num::u32_from_f32(row.y + 4.0)..num::u32_from_f32(row.y + row.height - 4.0);
        let spot = band.map(|y| (x, f64::from(y))).find(|(x, y)| {
            let cell = self
                .app
                .pixel_to_cell(winit::dpi::PhysicalPosition::new(*x, *y));
            let terminal = self.app.term.terminal().unwrap();
            cell.is_some_and(|cell| terminal.header_at_row(cell.row).is_some() == header)
        });
        self.act(Action::ToggleSidebar);
        spot.expect("a spot on both")
    }

    /// The left edge of row `row`'s close button, along the row's
    /// middle; the pointer is on the row, so the button is shown.
    fn close_edge(&mut self, row: usize) -> (f64, f64) {
        let (x, y) = self.sidebar_close(row);
        let renderer = self.app.view.renderer.as_ref().unwrap();
        let on = |x: &u32| {
            let at = (num::f32_from_u32(*x), num::f32_from_f64(y));
            renderer.sidebar_hit(at.0, at.1) == flux_renderer::SidebarHit::Close(row)
        };
        let left = (0..num::u32_from_f32(num::f32_from_f64(x)))
            .rev()
            .take_while(on)
            .last();
        (f64::from(left.unwrap()), y)
    }

    /// Nothing that a double-click does has been done: no field, no
    /// line put back in the box, no word selected.
    fn no_double_click(&self, what: &str) {
        assert!(!self.app.sidebar.is_naming(), "{what}");
        assert_eq!(self.input(), "", "{what}");
        let terminal = self.app.term.terminal().unwrap();
        assert_eq!(terminal.selection_text(), None, "{what}");
    }
}

/// A double-click on a tab's row opens its field; two presses 600 ms
/// apart do not. A third press is the field's and does nothing. Fails
/// on a field opened by any second press, or a third press that ends
/// it.
#[test]
fn a_double_click_on_a_tabs_row_opens_its_field() {
    let Some(mut t) = TestApp::two_tabs() else {
        return;
    };
    t.stop_clock();
    let (x, y) = t.sidebar_entry(0);
    t.click(x, y);
    t.app.clock_ahead += Duration::from_millis(600);
    t.click(x, y);
    assert!(!t.app.sidebar.is_naming(), "too slow");
    t.past_a_double_click();
    t.double_click_row(0);
    assert_eq!(t.current_tab(), 0);
    assert_eq!(t.name_field().map(|field| field.row), Some(0));
    t.type_text("api");
    t.click(x, y);
    assert_eq!(
        t.field(),
        ("api".into(), 3),
        "the third press is the field's"
    );
}

/// A double-click on a row, Esc, and another double-click there at
/// once: the field opens again, for opening it ended the run of
/// clicks. Fails on a run that goes on through the field, which
/// counts the third and fourth presses as the third of a run and the
/// first of the next.
#[test]
fn a_double_click_after_esc_opens_the_field_again() {
    let Some(mut t) = TestApp::two_tabs() else {
        return;
    };
    for time in ["first", "second"] {
        t.double_click_row(0);
        let row = t.name_field().map(|field| field.row);
        assert_eq!(row, Some(0), "the {time} time");
        t.key(NamedKey::Escape);
    }
}

/// On the open group's row a double-click names the group; on a
/// closed group's row the first press brings it forward, the rows
/// move, and the second press is guarded: no field. On the settings
/// page's row, no field: a page has no name to give. Fails on a field
/// opened by a guarded press, or on a page.
#[test]
fn a_double_click_names_the_open_group_and_never_a_closed_one_or_a_page() {
    let Some(mut t) = two_groups() else { return };
    t.double_click_row(1);
    assert_eq!(t.name_field().map(|field| field.row), Some(1));
    t.type_text("sites");
    t.key(NamedKey::Enter);
    assert_eq!(t.group_names(), [None, Some("sites".into())]);
    t.past_a_double_click();
    t.double_click_row(0);
    assert_eq!(t.current_tab(), 0, "the first group came forward");
    assert!(!t.app.sidebar.is_naming());

    let Some(mut t) = TestApp::new() else { return };
    t.act(Action::OpenSettings);
    t.double_click_row(1);
    assert!(t.app.term.settings_shown());
    assert!(!t.app.sidebar.is_naming());
}

/// While a field is open, a press on another row keeps the name and
/// does nothing more; the next press there is a click of its own, and
/// that tab comes on screen. A double-click on a row keeps the name at
/// its first press, and its second is a first click: that tab comes
/// on screen, and no field opens. A press on the row being named does
/// nothing, and no row is lit under the pointer. Fails on a press that
/// drops the name, one that goes on, or a field opened by the press
/// after.
#[test]
fn a_press_elsewhere_keeps_the_name_and_does_nothing_more() {
    let Some(mut t) = TestApp::two_tabs() else {
        return;
    };
    t.rename(Action::RenameTab);
    t.type_text("api");
    let (x, y) = t.sidebar_entry(1);
    t.click(x, y);
    assert_eq!(t.field(), ("api".into(), 3), "on its own row: nothing");
    let (x, y) = t.sidebar_entry(0);
    t.move_to(x, y);
    assert!(t.app.sidebar.offers_nothing(), "no row lit while naming");
    t.click(x, y);
    assert_eq!(t.tab_names(), [None, Some("api".into())]);
    assert_eq!(t.current_tab(), 1, "the press did nothing more");
    t.click(x, y);
    assert_eq!(t.current_tab(), 0, "the next is a click");

    t.rename(Action::RenameTab);
    t.type_text("web");
    t.double_click_row(1);
    assert_eq!(t.tab_names(), [Some("web".into()), Some("api".into())]);
    assert_eq!(t.current_tab(), 1);
    assert!(
        !t.app.sidebar.is_naming(),
        "the second press opened no field"
    );
}

/// Two quick presses on a tab's close button are two closes, and
/// open no field. A press on a row beside its close button, then one
/// on the button two or three pixels across, is a click and a close,
/// not a double-click on the row. Fails on a double-click asked
/// before the close button.
#[test]
fn two_presses_on_a_close_button_are_two_closes() {
    let Some(mut t) = TestApp::two_tabs() else {
        return;
    };
    t.act(Action::NewTab);
    t.stop_clock();
    let (x, y) = t.sidebar_close(0);
    t.click(x, y);
    t.click(x, y);
    assert_eq!(t.tabs(), 1);
    assert!(!t.app.sidebar.is_naming());

    let Some(mut t) = TestApp::two_tabs() else {
        return;
    };
    t.stop_clock();
    let (edge, y) = t.close_edge(1);
    t.click(edge - 2.0, y);
    t.click(edge + 1.0, y);
    assert_eq!(t.tabs(), 1, "the second press closed the tab");
    assert!(!t.app.sidebar.is_naming());
}

/// The field and the plus's menu are never open together: opening one
/// closes the other. A press on the plus keeps the name and opens no
/// menu; the next press opens it. Rename tab picked in the menu bar
/// closes the menu and opens the field. With the menu open, a chord a
/// person has bound to Rename tab is the menu's and opens no field,
/// and a double-click on a row closes the menu with its first press
/// (which counts for nothing) and opens no field. Fails on both open
/// at once.
#[test]
fn the_field_and_the_plus_menu_are_never_open_together() {
    let Some(mut t) = TestApp::new() else { return };
    t.rename(Action::RenameTab);
    t.type_text("api");
    t.click_plus();
    assert!(!t.plus_menu_open() && !t.app.sidebar.is_naming());
    assert_eq!(t.tab_names(), [Some("api".into())]);
    t.click_plus();
    assert!(t.plus_menu_open());
    t.rename(Action::RenameTab);
    assert!(!t.plus_menu_open() && t.app.sidebar.is_naming());
    t.key(NamedKey::Escape);

    t.rebind(&[("rename_tab", "cmd+i")]);
    t.click_plus();
    t.act(Action::RenameTab);
    assert!(t.plus_menu_open() && !t.app.sidebar.is_naming());
    t.double_click_row(0);
    assert!(!t.plus_menu_open() && !t.app.sidebar.is_naming());
}

/// Twenty commands run, `c0` to `c19`: the pane is full of blocks, a
/// header and a line of output each, and the view two lines up from
/// the foot, to scroll either way.
fn many_blocks() -> Option<TestApp> {
    let mut t = TestApp::new()?;
    for n in 0..20 {
        run(&mut t, 0, &format!("c{n}"));
    }
    t.act(Action::ScrollLineUp);
    t.act(Action::ScrollLineUp);
    Some(t)
}

/// The press that ends a naming, on another tab's row of a sidebar
/// shown for it, hides the sidebar, and its release comes over the
/// pane: the release is the press's, and selects no block there,
/// though a click there does. Fails on the release let through.
#[test]
fn the_release_of_the_press_that_ends_a_naming_goes_nowhere() {
    let Some(mut t) = many_blocks() else { return };
    t.act(Action::NewTab);
    t.feed(1, PROMPT);
    t.act(Action::PrevTab);
    let (x, y) = t.spot_on_row_and_pane(1, false);
    let selected = |t: &TestApp| t.app.term.terminal().unwrap().has_block_selection();
    t.act(Action::ToggleSidebar);
    t.click(x, y);
    assert!(selected(&t), "the premise: a click there selects a block");
    t.app
        .term
        .pane_mut()
        .unwrap()
        .terminal
        .clear_block_selection();
    t.past_a_double_click();
    t.rename(Action::RenameTab);
    t.click(x, y);
    assert!(!t.app.sidebar.visible && !selected(&t));
}

/// A press on a sidebar row and one on a pane, at one spot (the
/// sidebar hidden between them, or shown), in either order, on a
/// block's header or on its text, inside the double-click's time:
/// never one double-click. Fails on a run of clicks counted by place
/// and time alone.
#[test]
fn a_row_and_a_pane_pressed_in_turn_are_never_a_double_click() {
    for header in [true, false] {
        for row_first in [true, false] {
            let Some(mut t) = many_blocks() else { return };
            let (x, y) = t.spot_on_row_and_pane(0, header);
            t.stop_clock();
            for on_row in [row_first, !row_first] {
                if t.app.sidebar.visible != on_row {
                    t.act(Action::ToggleSidebar);
                }
                t.click(x, y);
            }
            t.no_double_click(&format!("header {header}, the row first {row_first}"));
        }
    }
}

/// A press on a block's header and one on its output below, at one
/// spot as the view scrolls a line between them, in either order:
/// never one double-click. Fails on a run of clicks counted by place
/// and time alone.
#[test]
fn a_header_and_text_pressed_in_turn_are_never_a_double_click() {
    for (scroll, header_first) in [
        (Action::ScrollLineUp, false),
        (Action::ScrollLineDown, true),
    ] {
        let Some(mut t) = many_blocks() else { return };
        let (x, y) = header_center(&mut t, "c15");
        let below = f64::from(t.app.view.renderer.as_ref().unwrap().cell_metrics().height);
        let y = if header_first { y } else { y + below };
        t.stop_clock();
        t.click(x, y);
        t.act(scroll);
        let cell = t
            .app
            .pixel_to_cell(winit::dpi::PhysicalPosition::new(x, y))
            .unwrap();
        let on_header = t
            .app
            .term
            .terminal()
            .unwrap()
            .header_at_row(cell.row)
            .is_some();
        assert_eq!(on_header, !header_first, "the premise: {scroll:?}");
        t.click(x, y);
        t.no_double_click(&format!("{scroll:?}"));
    }
}

/// A tab's row pressed, then, the tab above it gone, the next tab's
/// row slid under the pointer and pressed within a double-click's
/// time: two tabs pressed once each, and no field. Fails on a tab's
/// row counted by its place.
#[test]
fn a_row_that_slid_under_the_pointer_is_no_double_click() {
    let Some(mut t) = TestApp::two_tabs() else {
        return;
    };
    t.act(Action::NewTab);
    t.feed(2, PROMPT);
    t.stop_clock();
    let (x, y) = t.sidebar_entry(1);
    t.click(x, y);
    t.exit(0);
    t.click(x, y);
    assert_eq!(t.current_tab(), 1, "the tab that slid up came on screen");
    assert!(!t.app.sidebar.is_naming());
}

/// A word pressed in one tab's pane, the tab changed by its key, and
/// the same spot pressed in the other tab's pane within a
/// double-click's time: two panes pressed once each, and no word
/// selected. Two presses there in one pane select it. Fails on a
/// press in a pane counted by place and time alone.
#[test]
fn the_same_spot_in_two_tabs_panes_is_no_double_click() {
    let Some(mut t) = TestApp::two_tabs() else {
        return;
    };
    for shell in 0..2 {
        t.feed(shell, RUNNING);
        t.feed(shell, b"alpha bravo charlie\r\n");
        t.feed(shell, &finished(0));
        t.feed(shell, PROMPT);
    }
    let (x, y) = t.cell_center(0, 8);
    t.stop_clock();
    t.click(x, y);
    t.act(Action::PrevTab);
    t.click(x, y);
    t.no_double_click("one press in each tab");
    t.past_a_double_click();
    t.click(x, y);
    t.click(x, y);
    let terminal = t.app.term.terminal().unwrap();
    assert_eq!(terminal.selection_text().as_deref(), Some("bravo"));
}
